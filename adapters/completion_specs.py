#!/usr/bin/env python3
"""adapters/completion_specs.py — shared T7 ingestion of completion specs (2-R66b).

Two sources, one shape: `carapace` (carapace-sh/carapace-bin, generated cobra completers in
`completers/<platform>/<name>_completer/cmd/root.go`) and `fig` (withfig/autocomplete
`src/*.ts`).  The two adapters (`carapace.py`, `fig.py`) only fetch + parse their own format
into the normalised record below; this module maps it onto the claim ledger:

  record   {"name", "summary", "summary_record", "families": [...],
            "flags": [{"forms": ["--all", "-a"], "description": str|None,
                       "arity": "nullary"|"one"|"optional",
                       "values": [str]|None, "value_kind": "static"|"files"|..., "record": anchor}]}

  mapped program (name held by a family)     program:<family>:<name>, T1 has_option claims
      flag matches a T1 option by form        → option:<family>:<program>:<label> (label = the
                                                 T1 option's label; subject created under the
                                                 declared prefix if it does not exist yet):
          has_description   the spec's one-line description       (alternate, never conflict)
          has_value_domain  the spec's static value completions   (record {spec, values, kind})
          deviates_from     arity disagrees with T1 (nullary ↔ value-taking) → status conflict,
                            qualifiers.conflict_with = the T1 has_option claim id
      flag absent from T1                       → has_option on the program subject with a
                                                 T1-shaped record (id, forms, label, setting,
                                                 arity, description, spec, value_domain) and
                                                 qualifier t1_missing: a `missing_record` candidate
      T1 option matched by no spec flag         → only in the mismatch report (t1_only)
  name held by no family                      → proposed program:<sid>:<name> (has_summary)
  name held by a family but no applicable platform spec → skipped (counted)

The mismatch report (spec flag set vs T1 man/help flag set, per (family, program)) is written
to `<source>/<release>/_mismatch.json` and merged into
docs/2-research/data/program-surface/ADAPT-t7-completion-mismatch.json.
"""
from __future__ import annotations

import bisect
import collections
import json
import os
import re
import tarfile

from common import (LICENCES, OUT, RELEASE, TIER, Adapter, L, anchor, jptr, load_manifest, now_iso,
                    prefix_of, program_subject, proposed_program_subject, rel, sha256_file, source_dir)

MAX_DESC = 600
MAX_VALUES = 200
ARITY_SETTING = {"nullary": "flag", "one": "--arg V", "optional": "optional-arg"}


# ------------------------------------------------------------------ small text / form helpers
def clean_text(s, limit: int = MAX_DESC):
    if not isinstance(s, str):
        return None, False
    t = " ".join(s.split())
    if not t:
        return None, False
    if len(t) <= limit:
        return t, False
    return t[:limit - 1].rsplit(" ", 1)[0] + "…", True


def form_style(form: str) -> str:
    if form.startswith("--"):
        return "long"
    if form.startswith("-") and len(form) == 2:
        return "short"
    return "single-dash"


def form_record(form: str, arity: str) -> dict:
    attach = "none" if arity == "nullary" else ("optional" if arity == "optional" else "separate")
    return {"form": form, "style": form_style(form), "attachment": attach}


def primary_form(forms: list[str]) -> str:
    for f in forms:
        if f.startswith("--"):
            return f
    return forms[0]


def label_for(forms: list[str]) -> str:
    pf = primary_form(forms)
    if pf.startswith("--"):
        base = pf[2:]
    elif pf.startswith("-") and len(pf) == 2:
        return "short-" + pf[1].lower()
    else:
        base = pf.lstrip("-")
    out = re.sub(r"[^a-z0-9._-]+", "-", base.lower()).strip("-")
    return out[:60] or "opt"


OPTION_RE = re.compile(r"^option:[^:\s]+:[^:\s]+:[^:\s]+$")


# ------------------------------------------------------------------ T1 option index
class T1Index:
    """(family, program) -> the T1 has_option claims of that program, indexed by form."""

    def __init__(self, led: L.Ledger):
        self.led = led
        self.cache: dict = {}

    def get(self, family: str, program: str) -> dict:
        key = (family, program)
        if key in self.cache:
            return self.cache[key]
        rows = self.led.query(subject=program_subject(family, program), predicate="has_option", tier="T1")
        opts, by_form = [], {}
        for r in rows:
            v = r["value"] or {}
            rec = {"claim_id": r["claim_id"], "value": v, "source_id": r["source_id"],
                   "status": r["status"], "forms": [f.get("form") for f in (v.get("forms") or [])]}
            opts.append(rec)
            for f in (v.get("forms") or []):
                fm = f.get("form")
                if fm and fm not in by_form:
                    by_form[fm] = rec
        self.cache[key] = {"options": opts, "by_form": by_form}
        return self.cache[key]


# ------------------------------------------------------------------ mismatch accumulator
def new_pair(family: str, program: str, t1n: int, specn: int) -> dict:
    return {"family": family, "program": program, "t1_options": t1n, "spec_flags": specn,
            "matched": 0, "spec_only": [], "t1_only": [], "arity_conflict": [],
            "arity_optional": 0, "desc_same": 0, "desc_differ": 0, "ambiguous_forms": 0}


# ------------------------------------------------------------------ the mapper
def ingest_specs(sid: str, release: str, specs: list[dict], man: dict, extra: dict) -> dict:
    """Map the normalised completion-spec records onto the ledger and write the source's claims."""
    spec_lic = LICENCES[sid]
    policy = {"active_requires_existing": True, "active_prefixes": ["option:"],
              "proposed_prefixes": ["program:%s:" % sid]}
    a = Adapter(spec_lic, release, subject_policy=policy,
                inputs={"manifest": "data/sources/%s/%s/_manifest.json" % (sid, release),
                        "commit": man.get("inputs", {}).get("commit")})
    led = L.Ledger()
    t1 = T1Index(led)
    progs = a.program_universe()
    name_fams: dict[str, set] = collections.defaultdict(set)
    for fam, names in progs.items():
        for n in names:
            name_fams[n].add(fam)

    hits = collections.Counter()
    pairs: list[dict] = []
    n_proposed = 0
    mapped_names = set()
    invalid_names = []
    for spec in sorted(specs, key=lambda s: s["name"]):
        name = spec["name"]
        if "families" in spec:
            fams = spec["families"]
        else:
            fams = sorted(name_fams.get(name, ()))
        if not fams:
            if name_fams.get(name):
                # held by families but no applicable spec (platform) — handled by the adapter
                hits["platform_skipped"] += 1
                continue
            if not L.subject_ok(proposed_program_subject(sid, name)):
                invalid_names.append(name)
                continue
            n_proposed += 1
            a.unmapped.append(name)
            q = {"namespace": sid, "candidate_match": [], "spec_name": name,
                 "flag_count": len(spec["flags"]),
                 "sample_flags": [primary_form(f["forms"]) for f in spec["flags"][:8]],
                 "reason": "no family holds a program of this name"}
            for k in ("source_file", "platform"):
                if spec.get(k):
                    q[k] = spec[k]
            a.propose(proposed_program_subject(sid, name), "has_summary",
                      spec.get("summary") or name, "text", spec["summary_record"],
                      qualifiers=q)
            continue
        mapped_names.add(name)
        if not spec["flags"]:
            hits["spec_no_flags"] += 1
            continue
        for fam in sorted(fams):
            hits["pairs"] += 1
            hits["family:" + fam] += 1
            _emit_pair(a, t1, sid, fam, name, spec, pairs, hits, spec.get("platform"))

    led.close()
    a.unmapped = sorted(a.unmapped)
    extra = dict(extra)
    extra.update({
        "specs_total": len(specs),
        "names_mapped": len(mapped_names),
        "names_proposed": n_proposed,
        "program_family_pairs": len(pairs),
        "invalid_names": invalid_names[:20],
        "flags_per_program_median": _median([s["flags"].__len__() for s in specs]),
        "hits": {k: v for k, v in sorted(hits.items())},
    })
    extra["mismatch"] = summarise_pairs(pairs)
    mm = {"schema": "completion-mismatch/v1", "source_id": sid, "release": release,
          "generated_at": now_iso(), "specs": len(specs), "pairs": pairs,
          "mapped_names": sorted(mapped_names), "summary": extra["mismatch"]}
    with open(os.path.join(source_dir(sid, release), "_mismatch.json"), "w", encoding="utf-8") as fh:
        json.dump(mm, fh, indent=1, ensure_ascii=False)
    # the full per-pair detail goes to the summary JSON only in compact form
    top = sorted([p for p in pairs if p["spec_only"]], key=lambda p: (-len(p["spec_only"]), p["program"]))
    extra["mismatch"]["top_spec_only"] = [
        {"family": p["family"], "program": p["program"], "n": len(p["spec_only"]),
         "forms": p["spec_only"][:12]} for p in top[:25]]
    top = sorted([p for p in pairs if p["t1_only"]], key=lambda p: (-len(p["t1_only"]), p["program"]))
    extra["mismatch"]["top_t1_only"] = [
        {"family": p["family"], "program": p["program"], "n": len(p["t1_only"]),
         "forms": p["t1_only"][:12]} for p in top[:25]]
    extra["mismatch"]["top_arity_conflict"] = [
        {"family": p["family"], "program": p["program"], "items": p["arity_conflict"][:8]}
        for p in pairs if p["arity_conflict"]][:25]
    info = a.finish(extra=extra)
    info["manifest"] = man
    info["extra"] = extra
    return info


def _median(xs):
    xs = sorted(xs)
    return xs[len(xs) // 2] if xs else 0


def _emit_pair(a: Adapter, t1: T1Index, sid: str, family: str, program: str, spec: dict,
               pairs: list, hits: collections.Counter, platform: str | None) -> None:
    flags = spec["flags"]
    idx = t1.get(family, program)
    by_form = idx["by_form"]
    p = new_pair(family, program, len(idx["options"]), len(flags))
    matched_claims = set()
    for fl in flags:
        forms = fl["forms"]
        if not forms:
            continue
        # match on any form; long form first (forms are ordered long→short by the parsers)
        m = None
        for fm in forms:
            rec = by_form.get(fm)
            if rec is not None:
                m = rec
                break
        if m is None:
            hits["flag.spec_only"] += 1
            p["spec_only"].append(primary_form(forms))
            _emit_spec_only(a, sid, family, program, fl)
            continue
        hits["flag.matched"] += 1
        p["matched"] += 1
        matched_claims.add(m["claim_id"])
        distinct = {by_form[f]["claim_id"] for f in forms if f in by_form}
        if len(distinct) > 1:
            p["ambiguous_forms"] += 1
        _emit_matched(a, sid, family, program, fl, m, p, hits)

    seen_t1 = set()
    for rec in idx["options"]:
        if rec["claim_id"] in matched_claims:
            continue
        for fm in rec["forms"]:
            if fm and fm not in seen_t1:
                seen_t1.add(fm)
                p["t1_only"].append(fm)
    if p["t1_only"]:
        hits["flag.t1_only"] += len(p["t1_only"])
    pairs.append(p)


def _emit_spec_only(a: Adapter, sid: str, family: str, program: str, fl: dict) -> None:
    forms, arity = fl["forms"], fl["arity"]
    label = label_for(forms)
    pf = primary_form(forms)
    desc = fl.get("description")
    rec = {"id": "opt:%s:%s" % (program, pf),
           "forms": [form_record(f, arity) for f in forms],
           "label": label, "setting": ARITY_SETTING.get(arity, "flag"), "arity": arity,
           "description": desc, "spec": sid}
    if fl.get("values"):
        rec["value_domain"] = fl["values"]
    elif fl.get("value_kind"):
        rec["value_kind"] = fl["value_kind"]
    q = {"family": family, "program": program, "label": label, "forms": forms, "arity": arity,
         "spec": sid, "alternate": True, "t1_missing": True, "label_source": "spec"}
    if fl.get("value_kind"):
        q["value_kind"] = fl["value_kind"]
    if fl.get("truncated"):
        q["truncated"] = True
    if fl.get("platform"):
        q["platform"] = fl["platform"]
    a.emit(program_subject(family, program), "has_option", rec, "record", fl["record"],
           "extracted", 0.75, q)


def _emit_matched(a: Adapter, sid: str, family: str, program: str, fl: dict, m: dict,
                  p: dict, hits: collections.Counter) -> None:
    v = m["value"] or {}
    label = v.get("label")
    subj = "option:%s:%s:%s" % (family, program, label) if label else None
    if not subj or not OPTION_RE.match(subj):
        hits["flag.matched_unaddressable"] += 1
        return
    form = None
    for fm in fl["forms"]:
        if fm in (m["forms"] or ()):
            form = fm
            break
    form = form or fl["forms"][0]
    qbase = {"family": family, "program": program, "label": label, "form": form,
             "spec": sid, "t1_claim": m["claim_id"], "alternate": True}
    if fl.get("value_kind"):
        qbase["value_kind"] = fl["value_kind"]
    if fl.get("platform"):
        qbase["platform"] = fl["platform"]
    desc = fl.get("description")
    t1desc, _ = clean_text(v.get("description"), 100000)
    if desc:
        q = dict(qbase, field="description")
        if fl.get("truncated"):
            q["truncated"] = True
        a.emit(subj, "has_description", desc, "text", fl["record"], "extracted", 0.8, q, check_conflict=False)
        hits["claim.has_description"] += 1
        if t1desc:
            if _norm(desc) == _norm(t1desc):
                p["desc_same"] += 1
            else:
                p["desc_differ"] += 1
    if fl.get("values"):
        val = {"spec": sid, "command": program, "flag": form, "kind": "static",
               "values": fl["values"]}
        if fl.get("truncated"):
            val["truncated"] = True
        a.emit(subj, "has_value_domain", val, "record", fl["record"], "extracted", 0.8,
               dict(qbase, field="value_domain", count=len(fl["values"])), check_conflict=False)
        hits["claim.has_value_domain"] += 1
    # arity: T1 record vs spec
    t1a, sa = v.get("arity"), fl["arity"]
    if t1a and sa and t1a != sa:
        hard = (t1a == "nullary" and sa == "one") or (t1a == "one" and sa == "nullary")
        if hard:
            p["arity_conflict"].append({"form": form, "label": label, "t1": t1a, "spec": sa})
            hits["arity.conflict"] += 1
            val = {"claim": m["claim_id"], "subject": program_subject(family, program),
                   "predicate": "has_option", "field": "arity", "t1": t1a, "t7": sa,
                   "form": form, "spec": sid}
            q = dict(qbase, field="arity", t1=t1a, t7=sa, conflict_with=[m["claim_id"]],
                     conflict_tiers=["T1"], conflict_sources=[m["source_id"]], alternate=False)
            a.emit(subj, "deviates_from", val, "record", fl["record"], "extracted", 0.6, q,
                   status="conflict", check_conflict=False)
            a.conflict_n["deviates_from"] += 1
            if len(a.conflicts) < 300:
                a.conflicts.append({"subject": subj, "predicate": "deviates_from",
                                    "t7_value": val, "other_claims": [m["claim_id"]],
                                    "other_tiers": ["T1"], "other_sources": [m["source_id"]]})
        else:
            p["arity_optional"] += 1
            hits["arity.optional_differ"] += 1


def _norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", " ", (s or "").lower()).strip()


# ------------------------------------------------------------------ summary over pairs
def summarise_pairs(pairs: list[dict]) -> dict:
    tot = collections.Counter()
    by_family = collections.defaultdict(collections.Counter)
    for p in pairs:
        d = {"pairs": 1, "t1_options": p["t1_options"], "spec_flags": p["spec_flags"],
             "matched": p["matched"], "spec_only": len(p["spec_only"]),
             "t1_only": len(p["t1_only"]), "arity_conflict": len(p["arity_conflict"]),
             "arity_optional": p["arity_optional"], "desc_same": p["desc_same"],
             "desc_differ": p["desc_differ"], "ambiguous_forms": p["ambiguous_forms"]}
        for k, n in d.items():
            tot[k] += n
            by_family[p["family"]][k] += n
    tot["programs"] = len({(p["family"], p["program"]) for p in pairs})
    return {
        "pairs": tot["pairs"], "t1_options": tot["t1_options"], "spec_flags": tot["spec_flags"],
        "matched": tot["matched"], "spec_only": tot["spec_only"], "t1_only": tot["t1_only"],
        "arity_conflict": tot["arity_conflict"], "arity_optional_differ": tot["arity_optional"],
        "desc_same": tot["desc_same"], "desc_differ": tot["desc_differ"],
        "ambiguous_forms": tot["ambiguous_forms"],
        "by_family": {f: dict(c) for f, c in sorted(by_family.items())},
    }


def write_mismatch_report(release: str = RELEASE) -> dict | None:
    """Merge the per-source _mismatch.json files into ADAPT-t7-completion-mismatch.json."""
    srcs = {}
    for sid in ("carapace", "fig"):
        p = os.path.join(source_dir(sid, release), "_mismatch.json")
        if os.path.exists(p):
            srcs[sid] = json.load(open(p, encoding="utf-8"))
    if not srcs:
        return None
    out = {"schema": "ADAPT-t7-completion-mismatch/v1", "task": "2-R66b", "generated_at": now_iso(),
           "release": release, "tier": TIER,
           "what": "completion-spec flag set (T7) vs the T1 option set (man/help cards), per "
                   "(family, program). spec_only = flag in the spec but not in the T1 card "
                   "(missing_record candidate, ingested as a T7 has_option record); t1_only = "
                   "T1 option no spec flag names; arity_conflict = T1 and spec disagree "
                   "flag-vs-value (recorded as deviates_from, status conflict); "
                   "arity_optional_differ = one side says optional value; desc_differ = both "
                   "carry a description and the normalised text differs (alternate, not conflict).",
           "sources": {}, "by_family": {}}
    fam = collections.defaultdict(collections.Counter)
    for sid, d in srcs.items():
        s = dict(d["summary"])
        s["programs"] = [{"family": p["family"], "program": p["program"],
                          "t1_options": p["t1_options"], "spec_flags": p["spec_flags"],
                          "matched": p["matched"], "spec_only": len(p["spec_only"]),
                          "t1_only": len(p["t1_only"]), "arity_conflict": len(p["arity_conflict"]),
                          "arity_optional_differ": p["arity_optional"],
                          "desc_differ": p["desc_differ"]}
                         for p in d["pairs"]]
        s["samples"] = {
            "spec_only": [{"family": p["family"], "program": p["program"],
                           "forms": p["spec_only"][:20]} for p in d["pairs"] if p["spec_only"]][:40],
            "t1_only": [{"family": p["family"], "program": p["program"],
                         "forms": p["t1_only"][:20]} for p in d["pairs"] if p["t1_only"]][:40],
            "arity_conflict": [{"family": p["family"], "program": p["program"],
                                "items": p["arity_conflict"][:10]} for p in d["pairs"]
                               if p["arity_conflict"]][:40],
        }
        out["sources"][sid] = s
        for f, c in d["summary"]["by_family"].items():
            for k, n in c.items():
                fam[f][k] += n
    out["by_family"] = {f: dict(c) for f, c in sorted(fam.items())}
    names = {sid: set(d.get("mapped_names") or []) for sid, d in srcs.items()}
    out["names"] = {"mapped": {sid: len(v) for sid, v in names.items()},
                    "union": len(set().union(*names.values())) if names else 0,
                    "shared": len(set.intersection(*names.values())) if len(names) > 1 else 0}
    out["totals"] = {k: sum(out["sources"][s][k] for s in out["sources"])
                     for k in ("pairs", "t1_options", "spec_flags", "matched", "spec_only", "t1_only",
                               "arity_conflict", "arity_optional_differ", "desc_same", "desc_differ",
                               "ambiguous_forms")}
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "ADAPT-t7-completion-mismatch.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
    return out


# ------------------------------------------------------------------ selective tarball extract
def extract_selected(tarball: str, dest_dir: str, match, marker_name: str = ".extracted") -> list[str]:
    """Extract only the tarball members whose (top-dir-stripped) name matches the regex `match`.

    Idempotent: `marker_name` holds the tarball sha256 + the file count.  Returns the relative
    names extracted (or already present).
    """
    sha = sha256_file(tarball)
    marker = os.path.join(dest_dir, marker_name)
    if os.path.exists(marker):
        txt = open(marker, encoding="utf-8").read().split()
        if txt and txt[0] == sha:
            names = []
            for root, _dirs, files in os.walk(dest_dir):
                for fn in files:
                    if fn == marker_name:
                        continue
                    names.append(os.path.relpath(os.path.join(root, fn), dest_dir))
            return sorted(names)
    os.makedirs(dest_dir, exist_ok=True)
    rx = re.compile(match)
    names = []
    with tarfile.open(tarball, "r:gz") as tf:
        for m in tf.getmembers():
            if not m.isfile():
                continue
            parts = m.name.split("/", 1)
            if len(parts) < 2:
                continue
            rname = parts[1]
            if not rx.match(rname):
                continue
            target = os.path.join(dest_dir, rname)
            os.makedirs(os.path.dirname(target), exist_ok=True)
            fh = tf.extractfile(m)
            if fh is None:
                continue
            with open(target, "wb") as out:
                out.write(fh.read())
            os.utime(target, (m.mtime, m.mtime))
            names.append(rname)
    with open(marker, "w", encoding="utf-8") as fh:
        fh.write("%s %d\n" % (sha, len(names)))
    return sorted(names)


# ------------------------------------------------------------------ line lookup for anchors
class LineIndex:
    """offset → 1-based line number over a text file."""

    def __init__(self, path: str):
        self.text = open(path, encoding="utf-8", errors="replace").read()
        self.starts = [0]
        for i, ch in enumerate(self.text):
            if ch == "\n":
                self.starts.append(i + 1)
        self.sha = sha256_file(path)
        self.rel = rel(path)

    def line(self, offset: int) -> int:
        return bisect.bisect_right(self.starts, max(0, offset))

    def anchor(self, offset: int, pointer: str | None = None, end_offset: int | None = None) -> dict:
        kw = {"pointer": pointer} if pointer else {}
        ln = self.line(offset)
        el = self.line(end_offset) if end_offset is not None else None
        return anchor(self.rel, self.sha, line=ln, end_line=el, kind="source-record", **kw)
