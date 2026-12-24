#!/usr/bin/env python3
"""desc_extract.py — deterministic extractive description (2-R30 step 2a) and an expanded
deterministic selection (a+), measured against DESC-sample.json.

FLOOR (the field's literal definition, protocol 23 §2.3):
  man  : NAME line + first 1-3 prose paragraphs of DESCRIPTION
         (prose = not an option entry `-x ...`, not a lead-in ending in `:`, not a heading,
          >= 4 words); stop after the first paragraph that brings the total to >= 150 words.
  help : first prose paragraph after the usage block; if none, the first prose paragraph before
         it; then further prose paragraphs (max 3 total, stop at >= 150 words). A usage paragraph
         that carries prose under the synopsis (e.g. `Usage: ...\\nCompare FILE1 to FILE2 ...`)
         contributes its prose lines; synopsis lines are dropped; option-table lines are not prose.
EXPANDED (a+, free deterministic selector in the protocol 23 §2.3 order):
  man  : NAME + DESCRIPTION paragraphs, then OPTIONS, ENVIRONMENT, FILES, EXIT STATUS, NOTES,
         EXAMPLES, OPERANDS/COMMANDS/ARGUMENTS/DIAGNOSTICS/RETURN VALUE — paragraphs added until
         the per-doc length target is reached (never above 1000 words).
  help : pre-usage prose + paragraphs/runs after the usage block (prose and option tables), same rule.
Every sentence is a verbatim (whitespace-normalised) doc slice; it carries the doc-text span
{start, end} and span_exact (doc[start:end] == sentence after whitespace normalisation).

usage: desc_extract.py -> docs/2-research/data/program-surface/DESC-extractive.json
"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L

SAMPLE = L.SURF + "DESC-sample.json"
OUT = L.SURF + "DESC-extractive.json"
PARA_WORD_STOP = 150
MAX_PARAS = 3
TARGET_LO, TARGET_HI = 400, 1000


# ------------------------------------------------------------ length rule (protocol 23 §7 Q1)
def complexity(rec):
    """Complexity in [0,1]: 0.6 * doc size (window, 12k = 1) + 0.4 * option count (40 = 1)."""
    size = min(1.0, rec["window_chars"] / L.WINDOW)
    opts = min(1.0, rec["n_options"] / 40.0)
    return round(0.6 * size + 0.4 * opts, 4)


def length_target(rec):
    c = complexity(rec)
    t = 400 + 600 * c
    return int(min(TARGET_HI, max(TARGET_LO, round(t / 100.0) * 100)))


def complexity_parts(rec):
    return {"size_norm": round(min(1.0, rec["window_chars"] / L.WINDOW), 3),
            "options_norm": round(min(1.0, rec["n_options"] / 40.0), 3),
            "complexity": complexity(rec), "target_words": length_target(rec)}


# ------------------------------------------------------------ man units
def man_sections_map(text):
    out = {}
    for name, a, b in L.split_sections(text):
        out.setdefault(name, (a, b))
    return out


def units_man_floor(text, rec):
    """[(doc_start, doc_end, kind)] for NAME line and first DESCRIPTION prose paragraphs."""
    units, method = [], "man_name_description"
    secs = man_sections_map(text)
    if "NAME" in secs:
        a, b = secs["NAME"]
        first = L.paragraphs(text, a, b)
        if first:
            pa, pb = first[0]
            units.append((pa, pb, "name"))
    desc = None
    for k in ("DESCRIPTION",):
        if k in secs:
            desc = secs[k]
            break
    if desc is None:
        for k in secs:
            if k.startswith("DESCRIPTION"):
                desc = secs[k]
                break
    if desc is None:
        method = "man_name_only_no_description"
        return units, method
    prose = L.prose_paragraphs(text, *desc)
    tot = sum(L.n_words(L.norm_ws(text[u[0]:u[1]])) for u in units)
    for pa, pb in prose[:MAX_PARAS]:
        units.append((pa, pb, "description"))
        tot += L.n_words(L.norm_ws(text[pa:pb]))
        if tot >= PARA_WORD_STOP:
            break
    return units, method


def units_man_expanded_units(text, rec):
    """All eligible units in protocol order, unfilled."""
    secs = man_sections_map(text)
    units = []
    if "NAME" in secs:
        ps = L.paragraphs(text, *secs["NAME"])
        if ps:
            units.append((ps[0][0], ps[0][1], "name"))
    for k in L.ELIGIBLE_MAN:
        if k not in secs:
            continue
        a, b = secs[k]
        ps = L.paragraphs(text, a, b)
        prose = [(x, y) for x, y in ps if _is_prose(L.norm_ws(text[x:y]))]
        rest = [(x, y) for x, y in ps if (x, y) not in prose and len(L.norm_ws(text[x:y]).split()) >= 3]
        for pack in (prose, rest):
            for x, y in pack:
                units.append((x, y, k.lower()))
    return units


# ------------------------------------------------------------ help/sub units
def _classify_line(l):
    s = l.strip()
    if re.match(r"^(usage|Usage|USAGE)\s*:", s):
        return "usage"
    if re.match(r"^\s+-", l) or re.match(r"^[-+][A-Za-z0-9]", l):
        return "opt"
    if re.match(r"^(options|flags|commands|arguments|subcommands|parameters)\s*:?\s*$", s, re.I):
        return "opthead"
    return "text"


def _help_units(text):
    """Section-agnostic help units from line runs inside blank-line paragraphs.
    Returns [{a, b, par, is_usage, is_opt, prose}] in document order."""
    out = []
    for a, b in L.paragraphs(text, 0, len(text)):
        lines = []
        p = a
        for ln in text[a:b].split("\n"):
            lines.append((p, p + len(ln), ln))
            p += len(ln) + 1
        runs = []          # [class, start_off, end_off, [lines]]
        for (lo, hi, ln) in lines:
            if not ln.strip():
                continue
            c = _classify_line(ln)
            if c == "text" and runs and runs[-1][0] == "usage":
                # synopsis continuation under Usage:
                if ("[" in ln or "]" in ln or "{" in ln or "|" in ln) and not ln.rstrip().endswith("."):
                    c = "usage"
            if c == "usage" and runs and runs[-1][0] == "usage":
                runs[-1][2] = hi
                runs[-1][3].append(ln)
                continue
            if c == "opt" and runs and runs[-1][0] in ("opt", "opthead"):
                runs[-1][1] = runs[-1][1] if runs[-1][0] == "opt" else lo
                runs[-1][0] = "opt"
                runs[-1][2] = hi
                runs[-1][3].append(ln)
                continue
            if c == "opthead" and runs and runs[-1][0] == "opt":
                runs[-1][2] = hi
                runs[-1][3].append(ln)
                continue
            runs.append([c, lo, hi, [ln]])
        for c, lo, hi, lns in runs:
            par = L.norm_ws(text[lo:hi])
            if not par:
                continue
            is_usage = c == "usage"
            is_opt = c == "opt"
            prose = (c == "text") and _is_prose(par)
            out.append({"a": lo, "b": hi, "par": par, "is_usage": is_usage, "is_opt": is_opt,
                        "prose": prose})
    # absorb deeper-indented text runs that follow an option run (wrapped option descriptions)
    merged = []
    for u in out:
        if merged and not u["is_usage"] and not u["is_opt"] and merged[-1]["is_opt"]:
            prev = merged[-1]
            t0 = text[prev["b"]:u["b"]].split("\n")
            # are the previous option block and this run in the same blank-line paragraph?
            gap = text[prev["b"]:u["a"]]
            if "\n\n" not in gap and not gap.strip():
                ind_prev = len(prev["par"]) and len(text[prev["a"]:u["a"]].split("\n")[0]) - len(text[prev["a"]:u["a"]].split("\n")[0].lstrip())
                ind_u = len(text[u["a"]:u["b"]].split("\n")[0]) - len(text[u["a"]:u["b"]].split("\n")[0].lstrip())
                if ind_u > ind_prev:
                    prev["b"] = u["b"]
                    prev["par"] = L.norm_ws(text[prev["a"]:prev["b"]])
                    prev["prose"] = False
                    continue
        merged.append(u)
    return merged


def units_help_floor(text, rec):
    us = _help_units(text)
    uidx = next((i for i, p in enumerate(us) if p["is_usage"]), None)
    cands, method = [], "help_empty"
    if uidx is not None:
        cands = [p for p in us[uidx + 1:] if p["prose"]]
        method = "help_post_usage" if cands else "help_empty"
        if not cands:
            cands = [p for p in us[:uidx] if p["prose"]]
            method = "help_pre_usage" if cands else "help_empty"
    else:
        cands = [p for p in us if p["prose"]]
        method = "help_no_usage_first_prose" if cands else "help_empty"
    units, tot = [], 0
    for p in cands[:MAX_PARAS]:
        units.append((p["a"], p["b"], "description"))
        tot += L.n_words(p["par"])
        if tot >= PARA_WORD_STOP:
            break
    return units, method


def units_help_expanded_units(text, rec):
    us = _help_units(text)
    uidx = next((i for i, p in enumerate(us) if p["is_usage"]), None)
    units = []
    if uidx is not None:
        for p in us[:uidx]:
            if p["is_opt"] or p["is_usage"] or not p["prose"]:
                continue
            units.append((p["a"], p["b"], "description"))
    for p in us[(uidx + 1 if uidx is not None else 0):]:
        if p["is_usage"]:
            continue
        if len(p["par"].split()) < 3:
            continue
        units.append((p["a"], p["b"], "options" if p["is_opt"] else "description"))
    return units


def _is_prose(par):
    if len(par.split()) < 4:
        return False
    if L.is_option_entry(par) or L.is_leadin(par) or L.is_headingish(par):
        return False
    if not re.search(r"[a-z]{3}", par):
        return False
    return True


# ------------------------------------------------------------ selection
def fill_to(units, text, target):
    """Add paragraphs in order until total words >= target; never exceed 1000 words."""
    out, tot = [], 0
    for u in units:
        w = L.n_words(L.norm_ws(text[u[0]:u[1]]))
        if tot >= target:
            break
        if tot + w > TARGET_HI and tot > 0:
            continue
        out.append(u)
        tot += w
    return out


def units_floor(text, rec):
    if rec["kind"] == "man":
        return units_man_floor(text, rec)
    return units_help_floor(text, rec)


def units_eligible(text, rec):
    if rec["kind"] == "man":
        return units_man_expanded_units(text, rec)
    return units_help_expanded_units(text, rec)


# ------------------------------------------------------------ build sentences with spans
def build(text, units, doc_text):
    sents = []
    for (a, b, src) in units:
        par, pos = L.norm_with_map(text, a, b)
        for s, e in L.sentence_spans(par):
            st = par[s:e]
            if len(st.split()) < 2:
                continue
            ds, de = pos[s], pos[min(e, len(pos) - 1)]
            exact = L.norm_ws(doc_text[ds:de]) == L.norm_ws(st)
            sents.append({"text": st, "span": {"start": ds, "end": de, "unit": src}, "span_exact": exact})
    out_text = " ".join(x["text"] for x in sents)
    return out_text, sents


def measure(text, doc_opts):
    w = L.n_words(text)
    io = L.io_statements(text)
    return {"words": w, "chars": len(text), "n_sentences": len(L.sentence_spans(text)),
            "within_400_1000": TARGET_LO <= w <= TARGET_HI,
            "option_coverage": L.option_coverage(text, doc_opts),
            "io": io}


def main():
    sample = json.load(open(SAMPLE))
    docs = sample["docs"]
    recs = []
    for rec in docs:
        text = rec["text"]
        opts = L.option_names(text)
        units, method = units_floor(text, rec)
        ftext, fsents = build(text, units, text)
        fm = measure(ftext, opts)
        tgt = length_target(rec)
        elig = units_eligible(text, rec)
        avail = sum(L.n_words(L.norm_ws(text[a:b])) for a, b, _ in elig)
        eunits = fill_to(elig, text, tgt)
        etext, esents = build(text, eunits, text)
        em = measure(etext, opts)
        r = {"id": rec["id"], "kind": rec["kind"], "family": rec["family"], "program": rec["program"],
             "bucket": rec["bucket"], "text_chars": rec["text_chars"], "window_chars": rec["window_chars"],
             "n_options": rec["n_options"], "n_sections": len(rec.get("sections", [])),
             "has_description": rec.get("has_description"),
             "complexity": complexity_parts(rec), "available_words": avail,
             "floor": {"method": method, "text": ftext, "sentences": fsents, **fm},
             "expanded": {"method": "expanded_" + ("man" if rec["kind"] == "man" else "help"),
                          "text": etext, "sentences": esents, "reached_target": em["words"] >= tgt, **em}}
        recs.append(r)
        print(f'{r["id"]:8} {r["kind"]:4} b={r["bucket"]:6} tgt={tgt:4} avail={avail:5} floor={fm["words"]:4} {method:30} exp={em["words"]:4}', flush=True)

    def agg(rows):
        out = {"n": len(rows)}
        for v in ("floor", "expanded"):
            ws = sorted(r[v]["words"] for r in rows)
            out[v] = {"words_min": ws[0], "words_p10": ws[int(0.1 * len(ws))], "words_median": ws[len(ws) // 2],
                      "words_p90": ws[int(0.9 * len(ws))], "words_max": ws[-1],
                      "mean": round(sum(ws) / len(ws), 1),
                      "n_lt_400": sum(1 for x in ws if x < 400),
                      "n_within_400_1000": sum(1 for x in ws if 400 <= x <= 1000),
                      "n_gt_1000": sum(1 for x in ws if x > 1000)}
            cov = [r[v]["option_coverage"] for r in rows if r[v]["option_coverage"] is not None]
            out[v]["n_docs_with_options"] = len(cov)
            out[v]["option_coverage_mean"] = round(sum(cov) / len(cov), 3) if cov else None
            out[v]["option_coverage_zero"] = sum(1 for c in cov if c == 0)
            out[v]["has_input"] = sum(1 for r in rows if r[v]["io"]["has_input"])
            out[v]["has_output"] = sum(1 for r in rows if r[v]["io"]["has_output"])
            out[v]["has_both"] = sum(1 for r in rows if r[v]["io"]["has_input"] and r[v]["io"]["has_output"])
            out[v]["span_exact_all"] = all(s["span_exact"] for r in rows for s in r[v]["sentences"])
            out[v]["n_empty"] = sum(1 for r in rows if r[v]["words"] < 20)
        out["avail_lt_target"] = sum(1 for r in rows if r["available_words"] < r["complexity"]["target_words"])
        out["reached_target"] = sum(1 for r in rows if r["expanded"]["reached_target"])
        out["avail_words_median"] = sorted(r["available_words"] for r in rows)[len(rows) // 2]
        return out

    table = {"all": agg(recs)}
    for k in ("man", "help", "sub"):
        table[k] = agg([r for r in recs if r["kind"] == k])
    for b in ("thin", "normal", "long"):
        table[b] = agg([r for r in recs if r["bucket"] == b])
    payload = {"_note": "Extractive floor (protocol 23 §2.3 literal: NAME + 1-3 DESCRIPTION prose paragraphs for man, "
                        "first prose paragraph after usage for help) and expanded deterministic selection (same "
                        "section order, filled to the per-doc length target of the rule target = "
                        "clamp(round100(400 + 600*c), 400, 1000), c = 0.6*min(1,window/12000) + 0.4*min(1,options/40)). "
                        "Every sentence is a verbatim doc slice with its doc-text span; span_exact = "
                        "doc[start:end] equals the sentence after whitespace normalisation. available_words = "
                        "words in all eligible material (unfilled).",
                "sample": "DESC-sample.json", "n_docs": len(recs),
                "length_rule": {"formula": "target_words = clamp(round100(400 + 600 * c), 400, 1000)",
                                "c": "0.6 * min(1, window_chars/12000) + 0.4 * min(1, n_options/40)",
                                "range": [TARGET_LO, TARGET_HI]},
                "aggregate": table, "docs": recs}
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(payload, f, ensure_ascii=False, indent=1)
    print("\nwrote", OUT)
    print(json.dumps(table["all"], indent=1))


if __name__ == "__main__":
    main()
