#!/usr/bin/env python3
"""2-R83 — Q103 promotion inventory (read-only over the claim ledger).

Deterministic, no tokens, no writes to the ledger or the SQLite index.
Reads data/claims/claims.db (+ the JSONL claim rows it points at) and writes
Q103-promotion-inventory.json next to this script.

Procedure reproduced here (protocol 28 §15, draft):
  1. split the 59,435 proposed claims by whether their subject already carries a
     non-proposed claim (in-place) or is a pure placeholder;
  2. candidate generation for placeholders: normalised-name join to real base
     program subjects (same family for family-scoped sources, every family for
     family-agnostic sources), plus the in-card subcommand-node rule;
  3. evidence scoring (text overlap, flag overlap, node membership);
  4. classification: confident / ambiguous / rejected / orphan.
"""
import collections
import datetime
import json
import math
import os
import re
import sqlite3
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
DB = os.path.join(ROOT, "data", "claims", "claims.db")
OUT = os.path.join(os.path.dirname(__file__), "Q103-promotion-inventory.json")

AGNOSTIC = {"tldr", "carapace", "fig", "cheat-sheets", "nl2bash", "navi-cheats"}
CONTENTS = {"debian-contents", "ubuntu-contents", "ubuntu-cnf", "arch-files"}
STOP = set("""a an the of to and or for in on by with from is are was were be been it its this that
as at into not no you your can may will if then than so such but all any each more most other some
about over under up down out use used using uses""".split())

loose = lambda n: re.sub(r"[-_.]", "", n.strip().lower())


def tokens(*texts):
    out = set()
    for t in texts:
        if not t:
            continue
        for w in re.findall(r"[a-z0-9]+", t.lower()):
            if len(w) > 2 and w not in STOP:
                out.add(w)
    return out


def overlap(a, b):
    """containment of the smaller token set + jaccard."""
    if not a or not b:
        return {"shared": 0, "containment": 0.0, "jaccard": 0.0}
    inter = len(a & b)
    return {"shared": inter, "containment": round(inter / min(len(a), len(b)), 3),
            "jaccard": round(inter / len(a | b), 3)}


def q(db, sql, *args):
    return db.execute(sql, args).fetchall()


_FH = {}


def val(row):
    """read the claim JSON a row points at (file handles cached)"""
    path, off, ln = row
    if not os.path.isabs(path):
        path = os.path.join(ROOT, path)
    fh = _FH.get(path)
    if fh is None:
        fh = _FH[path] = open(path, "rb")
    fh.seek(off)
    return json.loads(fh.read(ln))


def valtext(c):
    """the text a proposed claim carries (for evidence scoring)"""
    v = c.get("value")
    out = []
    if isinstance(v, str):
        out.append(v)
    elif isinstance(v, dict):
        for k in ("text", "summary", "description", "usage", "short", "name", "label",
                  "command", "first_command", "shortcmd"):
            x = v.get(k)
            if isinstance(x, str):
                out.append(x)
        for k in ("sentences", "examples", "options"):
            x = v.get(k)
            if isinstance(x, list):
                for e in x[:8]:
                    if isinstance(e, dict):
                        out.append(str(e.get("text") or e.get("command") or e.get("name") or ""))
                    elif isinstance(e, str):
                        out.append(e)
    ql = c.get("qualifiers", {})
    for k in ("first_example", "first_intent", "sample_flags", "first_command"):
        x = ql.get(k)
        if isinstance(x, str):
            out.append(x)
        elif isinstance(x, list):
            out += [str(y) for y in x[:12]]
    return " ".join(out)


def main():
    db = sqlite3.connect("file:%s?mode=ro" % DB, uri=True)
    now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")

    total_claims = q(db, "select count(*) from claims")[0][0]
    total_subjects = q(db, "select count(*) from subjects")[0][0]

    # ---------- 1. the proposed set ----------
    prop = q(db, "select claim_id, subject, predicate, source_id, tier, method, file, offset, length "
                 "from claims where status='proposed'")
    prop_subjects = sorted({r[1] for r in prop})
    real_subjects = {r[0] for r in q(db, "select distinct subject from claims where status!='proposed'")}
    pure = sorted(s for s in prop_subjects if s not in real_subjects)

    by_source = collections.defaultdict(lambda: {"claims": 0, "subjects": set()})
    by_pred = collections.Counter()
    by_ns = collections.Counter()
    split = {"in_place": {"subjects": set(), "claims": 0}, "placeholder": {"subjects": set(), "claims": 0}}
    for r in prop:
        s = r[1]
        by_source[r[3]]["claims"] += 1
        by_source[r[3]]["subjects"].add(s)
        by_pred[r[2]] += 1
        by_ns[s.split(":", 2)[1]] += 1
        k = "in_place" if s in real_subjects else "placeholder"
        split[k]["subjects"].add(s)
        split[k]["claims"] += 1
    for v in by_source.values():
        v["subjects"] = len(v["subjects"])

    # ---------- 2. the real program universe ----------
    real_prog = sorted(s for s in real_subjects if s.startswith("program:"))
    base_prog = sorted(s for s in real_prog if "#" not in s)
    idx_exact = collections.defaultdict(list)
    idx_loose = collections.defaultdict(list)
    for s in base_prog:
        fam, body = s.split(":", 2)[1:]
        idx_exact[body.lower()].append(s)
        idx_loose[loose(body)].append(s)

    # per-subject evidence cache: program texts, option labels, subcommands
    texts = {}
    opts = {}
    subs = {}
    child_parents = collections.defaultdict(set)

    def sub_text(subject):
        if subject in texts:
            return texts[subject]
        rows = q(db, "select file, offset, length from claims where subject=? and status='active' "
                     "and predicate in ('has_summary','has_description','has_usage')", subject)
        t = []
        for r in rows:
            c = val(r)
            t.append(valtext(c))
        texts[subject] = tokens(*t)
        return texts[subject]

    def sub_opts(subject):
        if subject in opts:
            return opts[subject]
        fam, body = subject.split(":", 2)[1:]
        rows = q(db, "select distinct subject from claims where subject like ? and status='active' "
                     "and predicate in ('has_option','has_field')", "option:%s:%s:%%" % (fam, body))
        o = {r[0].rsplit(":", 1)[-1].lstrip("-") for r in rows}
        opts[subject] = o
        return o

    card_nodes = {}

    def _walk_nodes(nodes, prefix, acc):
        for n in nodes or []:
            nm = (n.get("name") or "").lower()
            if not nm:
                continue
            path = prefix + nm
            acc.add(path)
            acc.add(nm)
            _walk_nodes(n.get("children"), path + "/", acc)

    def card_tree(subject):
        """node names and paths of the programme's card subcommands[] tree (read-only)"""
        if subject in card_nodes:
            return card_nodes[subject]
        names = set()
        rows = q(db, "select file, offset, length from claims where subject=? and status='active' "
                     "and predicate='card_meta'", subject)
        if rows:
            c = val(rows[0])
            f = c.get("source", {}).get("record", {}).get("file")
            if f:
                fp = f if os.path.isabs(f) else os.path.join(ROOT, f)
                if os.path.exists(fp):
                    card = json.load(open(fp))
                    _walk_nodes((card.get("subcommands") or {}).get("value"), "", names)
        card_nodes[subject] = names
        return names

    def sub_subs(subject):
        """subcommand names + depth-1/2 nodes of the programme's card"""
        if subject in subs:
            return subs[subject]
        rows = q(db, "select file, offset, length from claims where subject=? and status='active' "
                     "and predicate='has_subcommand'", subject)
        names, depth1 = set(), set()
        for r in rows:
            c = val(r)
            v = c.get("value", {})
            if isinstance(v, dict) and v.get("name"):
                names.add(v["name"].lower())
                if v.get("depth") == 1:
                    depth1.add(v["name"].lower())
        subs[subject] = (names, depth1)
        return subs[subject]

    # placeholder claim rows grouped by subject
    placeholder_rows = collections.defaultdict(list)
    for r in prop:
        if r[1] not in real_subjects:
            placeholder_rows[r[1]].append(r)

    # ---------- 3. candidate generation + evidence ----------
    pairs = []
    class_counts = collections.Counter()
    class_claims = collections.Counter()
    node_conf = {"checked": 0, "parent_real": 0, "node_in_card_depth1": 0, "claims": 0}
    for s in pure:
        rows = placeholder_rows[s]
        fam, body = s.split(":", 2)[1:]
        kind = ("node" if "#" in body else
                "agnostic" if fam in AGNOSTIC else
                "contents" if fam in CONTENTS else "other")
        if kind == "node":
            base, node = body.split("#", 1)
            parent = "program:%s:%s" % (fam, base)
            node_conf["checked"] += 1
            node_conf["claims"] += len(rows)
            ok = parent in real_subjects
            node_conf["parent_real"] += int(ok)
            if ok:
                hit = node.lower() in card_tree(parent)
                node_conf["node_in_card_depth1"] += int(hit)
                if hit:
                    class_counts["confident_node"] += 1
                    class_claims["confident_node"] += len(rows)
                    pairs.append({"placeholder": s, "target": s, "kind": "node",
                                  "class": "confident_node",
                                  "evidence": {"parent": parent, "node_in_card_depth1": True},
                                  "claims": len(rows), "pairs": 1})
                else:
                    class_counts["ambiguous_node"] += 1
                    class_claims["ambiguous_node"] += len(rows)
                    pairs.append({"placeholder": s, "target": s, "kind": "node",
                                  "class": "ambiguous_node",
                                  "evidence": {"parent": parent, "node_in_card_depth1": False},
                                  "claims": len(rows), "pairs": 1})
            else:
                class_counts["orphan_node"] += 1
                class_claims["orphan_node"] += len(rows)
            continue

        name = body
        cand = idx_exact.get(name.lower(), [])
        tier = "exact"
        if not cand:
            cand = idx_loose.get(loose(name), [])
            tier = "separator"
        if kind == "agnostic":
            pass                                  # every family is a target
        else:
            cand = [c for c in cand if c.split(":", 2)[1] == fam]
            if not cand:
                # a naming candidate exists in another family only -> not applicable
                cross = idx_exact.get(name.lower(), []) or idx_loose.get(loose(name), [])
                class_counts["orphan"] += 1
                class_claims["orphan"] += len(rows)
                ec = {"name_tier": None, "cross_family_candidates": sorted(cross)[:5],
                      "cross_family_candidate_count": len(cross)}
                pairs.append({"placeholder": s, "target": None, "kind": kind, "class": "orphan",
                              "evidence": ec, "claims": len(rows)})
                continue
        if not cand:
            class_counts["orphan"] += 1
            class_claims["orphan"] += len(rows)
            pairs.append({"placeholder": s, "target": None, "kind": kind, "class": "orphan",
                          "evidence": {"name_tier": tier, "candidates": 0}, "claims": len(rows)})
            continue

        # evidence for each candidate; one pair per (placeholder -> target)
        ptext, pops = set(), set()
        for r in rows:
            c = val((r[6], r[7], r[8]))
            ptext |= tokens(valtext(c))
            pops |= {str(x).lstrip("-").lower() for x in c.get("qualifiers", {}).get("sample_flags", [])}
        subj_pairs = []
        for cand_s in cand:
            ov = overlap(ptext, sub_text(cand_s))
            copt = sub_opts(cand_s)
            flag_ov = len(pops & copt) if pops and copt else 0
            agree = (ov["shared"] >= 2 and ov["containment"] >= 0.5) or \
                    (bool(pops) and bool(copt) and flag_ov >= max(2, 0.5 * min(len(pops), len(copt))))
            contradict = (bool(ptext) and bool(texts.get(cand_s)) and ov["shared"] <= 1) or \
                         (bool(pops) and bool(copt) and flag_ov == 0 and len(copt) >= 3)
            state = "agree" if agree else ("contradict" if contradict else "thin")
            ev = {"name_tier": tier, "text": ov, "flag_overlap": flag_ov,
                  "proposed_flags": len(pops), "candidate_flags": len(copt), "state": state}
            subj_pairs.append({"placeholder": s, "target": cand_s, "kind": kind,
                               "class": {"agree": "confident_name", "contradict": "rejected_name",
                                         "thin": "ambiguous"}[state],
                               "evidence": ev, "claims": len(rows)})
        # the subject's own class: best of its pairs; claims counted once
        order = {"confident_name": 0, "ambiguous": 1, "rejected_name": 2}
        subj_cls = sorted((p["class"] for p in subj_pairs), key=lambda c: order[c])[0]
        class_counts[subj_cls] += 1
        class_claims[subj_cls] += len(rows)
        pairs.extend(subj_pairs)

    # ---------- 4. in-place claims: what kind of pending field ----------
    inplace_kind = collections.Counter()
    inplace_kind_claims = collections.Counter()
    sample = {}
    for r in prop:
        s = r[1]
        if s in real_subjects:
            key = "%s/%s" % (r[3], r[2])
            inplace_kind[key] += 1
            inplace_kind_claims[key] += 1
    for r in prop:
        if r[1] in real_subjects and r[3] in ("cards", "cards-development") and r[2] == "has_summary" and "sample" not in sample:
            c = val((r[6], r[7], r[8]))
            v = c.get("value")
            sample["cards_has_summary_proposed"] = {
                "claim_id": r[0], "subject": r[1],
                "value_keys": sorted(v.keys()) if isinstance(v, dict) else type(v).__name__,
                "value_preview": json.dumps(v)[:400],
                "qualifiers": {k: c["qualifiers"][k] for k in list(c["qualifiers"])[:8]},
            }
        if r[1] in real_subjects and r[3] == "labels" and "sample" not in sample:
            c = val((r[6], r[7], r[8]))
            sample["labels_has_label_proposed"] = {"claim_id": r[0], "subject": r[1],
                                                   "value_preview": json.dumps(c.get("value"))[:300]}

    # ---------- 5. orphan corroboration + placeholder name clustering ----------
    other = collections.defaultdict(set)
    for (s,) in q(db, "select subject from subjects"):
        if s.startswith("program:"):
            continue
        cls = s.split(":", 1)[0]
        body = s.rsplit(":", 1)[-1]
        other[(cls, body.lower())].add(s)
    orphan_names = sorted({p["placeholder"].split(":", 2)[2].split("#")[0]
                           for p in pairs if p["class"] == "orphan"})
    corroborated = {}
    for n in orphan_names:
        hits = []
        for cls in ("doc", "package", "knob", "service", "capability"):
            hits += sorted(other.get((cls, n.lower()), []))[:1]
        if hits:
            corroborated[n] = hits[:3]
    ns_of = collections.defaultdict(set)
    for s in prop_subjects:
        ns_of[s.split(":", 2)[2].split("#")[0].lower()].add(s.split(":", 2)[1])
    clusters = {n: sorted(v) for n, v in ns_of.items() if len(v) > 1}
    pure_clusters = collections.Counter()
    for n, v in ns_of.items():
        vv = sorted(v)
        if len(vv) > 1:
            pure_clusters["+".join(vv)] += 1

    # ---------- 6. aggregate ----------
    def cls_claims(c):
        return class_claims.get(c, 0)

    confident_pairs = [p for p in pairs if p["class"].startswith("confident")]
    amb = [p for p in pairs if p["class"].startswith("ambiguous")]
    rej = [p for p in pairs if p["class"].startswith("rejected")]
    orph = [p for p in pairs if p["class"] == "orphan" or p["class"] == "orphan_node"]

    confident_claims = sum(p["claims"] for p in confident_pairs)
    ambiguous_claims = sum(p["claims"] for p in amb)
    rejected_claims = sum(p["claims"] for p in rej)
    orphan_claims = sum(p["claims"] for p in orph)
    inplace_claims = split["in_place"]["claims"]

    # LLM adjudication estimate for the ambiguous set only
    TOK_IN, TOK_OUT = 700, 60
    item_cap = 30                      # ambiguous items batched per prompt
    n_amb_items = len(amb)
    batches = math.ceil(n_amb_items / item_cap) if n_amb_items else 0
    est_tokens = batches * (TOK_IN + TOK_OUT)

    out = {
        "round": "2-R83", "generated_at": now,
        "ledger": {"db": "data/claims/claims.db", "claims": total_claims, "subjects": total_subjects,
                   "proposed_claims": len(prop), "proposed_subjects": len(prop_subjects),
                   "real_subjects_with_active_claims": len(real_subjects),
                   "real_program_subjects": len(real_prog), "real_base_program_subjects": len(base_prog)},
        "proposed_by_source": dict(sorted(by_source.items(), key=lambda x: -x[1]["claims"])),
        "proposed_by_predicate": dict(by_pred.most_common()),
        "proposed_subjects_by_namespace": dict(by_ns.most_common()),
        "split": {k: {"subjects": len(v["subjects"]), "claims": v["claims"]} for k, v in split.items()},
        "in_place": {"by_source_predicate": dict(inplace_kind.most_common()),
                     "samples": sample},
        "placeholder": {"subjects": len(pure), "claims": sum(len(v) for v in placeholder_rows.values()),
                        "subjects_by_class": dict(collections.Counter(
                            ("node" if "#" in s.split(":", 2)[2] else
                             "agnostic:" + s.split(":", 2)[1] if s.split(":", 2)[1] in AGNOSTIC else
                             "contents:" + s.split(":", 2)[1]) for s in pure))},
        "join": {
            "name_index": {"exact": "lowercase(name)", "separator": "lowercase with [-_.] removed"},
            "family_rule": "family-scoped sources join within their own family only; family-agnostic "
                           "sources (tldr, carapace, fig, cheat-sheets, nl2bash, navi-cheats) expand to "
                           "every family, one pair per (proposed -> target)",
            "records_total": len(pairs),
            "candidate_pairs": len([p for p in pairs if p["target"]]),
            "orphan_records": len([p for p in pairs if not p["target"]]),
            "cross_family_named_orphans": len([p for p in pairs if p["class"] == "orphan"
                                               and p["evidence"].get("cross_family_candidate_count")]),
            "classes": dict(class_counts),
            "class_claims": dict(class_claims),
            "node_check": node_conf,
            "confident_pairs": len(confident_pairs), "confident_claims": confident_claims,
            "ambiguous_pairs": len(amb), "ambiguous_claims": ambiguous_claims,
            "rejected_pairs": len(rej), "rejected_claims": rejected_claims,
            "orphan_subjects": len(orph),
            "orphan_claims": orphan_claims,
            "in_place_claims": inplace_claims,
        },
        "llm_adjudication": {"needed": bool(amb), "items": n_amb_items,
                             "prompt_tokens_est": TOK_IN, "completion_tokens_est": TOK_OUT,
                             "items_per_batch": item_cap, "batches": batches,
                             "estimated_tokens": est_tokens},
        "expected_cleared": {
            "confident_claims": confident_claims,
            "confident_pct_of_proposed": round(100.0 * confident_claims / len(prop), 2),
            "confident_pct_of_placeholder": round(
                100.0 * confident_claims / max(1, sum(len(v) for v in placeholder_rows.values())), 2),
            "decided_claims": sum(class_claims.values()) + inplace_claims,
            "decided_pct": round(100.0 * (confident_claims + ambiguous_claims + rejected_claims + orphan_claims + inplace_claims) / len(prop), 2),
            "promotable_now": confident_claims,
        },
        "orphan": {"distinct_names": len(orphan_names), "with_other_class_subject": len(corroborated),
                   "corroborated_sample": dict(list(sorted(corroborated.items()))[:40])},
        "placeholder_name_clusters": {"names_in_multiple_namespaces": len(clusters),
                                      "top": dict(pure_clusters.most_common(15))},
        "pairs": sorted(pairs, key=lambda p: (p["class"] or "", p["placeholder"])),
        "confident_list": [{"placeholder": p["placeholder"], "target": p["target"],
                            "name_tier": p["evidence"].get("name_tier"),
                            "text": p["evidence"].get("text"),
                            "state": p["evidence"].get("state")}
                           for p in confident_pairs if p["kind"] != "node"],
    }
    with open(OUT, "w") as fh:
        json.dump(out, fh, indent=1, sort_keys=False)
    print("wrote", OUT, os.path.getsize(OUT), "bytes")
    print(json.dumps({k: out[k] for k in ("split", "join", "expected_cleared", "llm_adjudication")}, indent=1)[:4000])


if __name__ == "__main__":
    main()
