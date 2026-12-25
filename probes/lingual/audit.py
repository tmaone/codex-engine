#!/usr/bin/env python3
"""LINGUAL audit: measure the linguistic state of every card field, corpus-wide.

Reads data/cards/<snapshot>/<program>/card.json (schema v1.1) and writes one JSON
report: docs/2-research/data/program-surface/LINGUAL-audit.json.

Every metric is a regex or a length rule stated in `definitions` so the number can
be recomputed and contested. No model, no sampling: all 9,503 cards, all records.
"""
import argparse
import json
import os
import re
import statistics
import sys
import glob
import time

WORD = re.compile(r"\S+")

VAGUE = ["etc", "various", "miscellaneous", "several", "and so on", "among others",
         "such as", "and/or", "more information", "see above", "some"]

ACTION_VERBS = set("""
accept access add allow append apply ask assume attach avoid bind block build call change
check choose clear close compare compile complete compress compute configure connect contain
convert copy count create decode decrease define delay delete describe detect determine
disable discard display do download drop dump duplicate emit enable encode enter enumerate
erase escape examine exclude execute exit expand export extract fail fetch filter find finish
flush follow force format forward generate get give grant handle hide ignore implement import
include increase indicate inherit insert install interpret invoke join keep kill launch
limit list load lock log look make mark match mention merge modify mount move name number
open operate output override pack pad parse pass perform pipe place point print process
produce prompt protect provide publish purge push put query read rebuild receive record
redirect reduce refresh reject reload remove rename repeat replace report request require
reset resolve restart restore restrict resume retain retrieve return run save scan schedule
search select send set share show shut signal skip sleep sort specify split start stop store
strip suggest supply suppress switch sync tell test toggle touch trace track transform
translate treat truncate try turn uninstall unlock unset update upload use validate verify
wait warn watch wrap write
""".split())

VALUE_KIND = re.compile(
    r"<[a-z][^>]*>|\b(?:a|an|the)\s+(?:number|integer|string|path|file|directory|list|name|"
    r"seconds?|bytes?|size|port|user|host|url|pattern|regex|expression|format|mode|level|time|"
    r"date|command|program|address|key|id|character|letter|digit|value|word|line)\b|"
    r"\bone of\b|\bvalues? (?:(?:are|is|include|may be|can be)|of the form)\b|\bcan be one of\b|"
    r"\bin the form\b|\bspecified as\b|\b(?:followed by|takes) (?:a|an|the)\b", re.I)

DEFAULT = re.compile(r"\b(default|by default|unless|initially|if not set|when not set)\b", re.I)

INTERACTION = re.compile(
    r"\b(equivalent to|same as|same effect as|implies|requires|overrides?|ignored|"
    r"incompatible|mutually exclusive|cannot be used with|must not|only (?:with|if|when)|"
    r"when combined with|takes precedence|supersedes|alias for|instead of|without)\b", re.I)

LITERAL = re.compile(
    r"(?<![\w-])-{1,2}[A-Za-z][A-Za-z0-9-]*|/[A-Za-z0-9_.][A-Za-z0-9_./-]*|"
    r"\b[A-Z][A-Z0-9_]{2,}\b|\b\d+\b|\"[^\"]{1,40}\"|'[^']{1,40}'")

ENV_EFFECT = re.compile(
    r"\b(sets?|specifies|controls|determines|indicates|selects|changes|prefix|suffix|used by|"
    r"used when|used as|used to|tells|holds|contains the)\b", re.I)

ENV_TYPE = re.compile(
    r"\b(path|paths|number|integer|boolean|string|list|file|directory|mask|octal|"
    r"decimal|seconds?|bytes?)\b", re.I)

PRECEDENCE = re.compile(
    r"\b(overrides?|takes precedence|precedence|ignored|supersedes|wins|higher priority|"
    r"first one found|last one wins)\b", re.I)

CONFIG_FORMAT = re.compile(
    r"\b(format|one per line|one entry per line|lines? (?:of|with|containing)|syntax|each line|"
    r"colon|key[ =]|key-value|contains?|consists of|fields? (?:are|is)|whitespace)\b", re.I)

CONFIG_WHAT_READ = re.compile(
    r"\b(read|reads|read by|used|contains?|lists?|specifies|sets|holds|defines|describes|"
    r"provides|stores|configures)\b", re.I)

CONFIG_EVIDENCE = {"man-files": 1}


def words(t):
    return len(WORD.findall(t)) if t else 0


def pct(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    k = (len(xs) - 1) * p / 100.0
    f = int(k)
    c = min(f + 1, len(xs) - 1)
    return round(xs[f] + (xs[c] - xs[f]) * (k - f), 1)


def dist(xs):
    if not xs:
        return {"n": 0}
    return {"n": len(xs), "p10": pct(xs, 10), "p25": pct(xs, 25), "p50": pct(xs, 50),
            "p75": pct(xs, 75), "p90": pct(xs, 90), "p99": pct(xs, 99),
            "mean": round(sum(xs) / len(xs), 2), "max": max(xs),
            "zero": sum(1 for x in xs if x == 0)}


def share(n, d):
    return round(100.0 * n / d, 1) if d else None


def vague_hits(t):
    low = t.lower()
    n = 0
    for v in VAGUE:
        if v in ("etc", "some", "several", "such as"):
            n += len(re.findall(r"\b" + re.escape(v) + r"\b", low))
        else:
            n += low.count(v)
    return n


def starts_with_verb(t):
    if not t:
        return False
    m = re.match(r"\s*\"?([A-Za-z][A-Za-z-]*)", t)
    if not m:
        return False
    w0 = m.group(1).lower()
    if w0 in ACTION_VERBS:
        return True
    # strip trailing 's' / 'ed' and retry (third person, past)
    for suf in ("s", "es", "ed", "ing"):
        if w0.endswith(suf) and w0[: -len(suf)] in ACTION_VERBS:
            return True
    return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cards", default="data/cards")
    ap.add_argument("--out", default="docs/2-research/data/program-surface/LINGUAL-audit.json")
    args = ap.parse_args()

    snaps = sorted(d for d in glob.glob(os.path.join(args.cards, "*")) if os.path.isdir(d)
                   and not os.path.basename(d).startswith("_"))
    t0 = time.time()

    # accumulators
    A = {
        "cards": 0, "snapshots": [os.path.basename(s) for s in snaps],
        "description": [], "description_band": 0, "description_ge400": 0,
        "description_short_flag": 0, "description_available": [],
        "synopsis": [], "usage": [], "usage_invocations": 0, "usage_without_invocation": 0,
        "outcome": [], "outcome_exit_documented": 0, "outcome_effects": [],
        "option_desc": [], "option_desc_per_family": {}, "option_label_words": [],
        "option_label_placeholder": 0, "option_label_word": 0, "option_total": 0,
        "option_valued": 0, "option_valued_desc": [], "option_valued_desc_same": 0,
        "option_valued_kind": {}, "option_forms_long": 0,
        "pos_desc": [], "input_desc": [], "output_desc": [],
        "env": 0, "env_desc_words": [], "env_kind": {}, "env_default_nonnull": 0,
        "cfg": 0, "cfg_desc_words": [], "cfg_format": 0, "cfg_role": {},
        "aspects_option": {}, "aspects_env": {}, "aspects_cfg": {}, "aspects_outcome": {},
        "aspects_desc": {},
        "vague_option": 0, "vague_option_words": 0, "vague_env": 0, "vague_cfg": 0,
        "vague_desc": 0, "vague_desc_total": 0,
        "literal_option": 0, "literal_env": 0, "literal_cfg": 0,
        "desc_words_by_family": {}, "opt_words_by_family": {},
        "empty_examples": {"option": [], "env": [], "cfg": [], "description": []},
        "one_word_examples": {"option": []},
    }

    def bump(d, key, n=1):
        d[key] = d.get(key, 0) + n

    for snap in snaps:
        fam = os.path.basename(snap).split("-arm64")[0].split("-")[0]
        A["option_desc_per_family"].setdefault(fam, [])
        A["desc_words_by_family"].setdefault(fam, [])
        A["opt_words_by_family"].setdefault(fam, [])
        cards = sorted(glob.glob(os.path.join(snap, "*", "card.json")))
        for path in cards:
            try:
                c = json.load(open(path))
            except Exception as e:  # pragma: no cover
                print("bad card", path, e, file=sys.stderr)
                continue
            A["cards"] += 1
            prog = c.get("program", {}).get("value", {}).get("name")

            def text_of(field):
                f = c.get(field)
                if isinstance(f, dict):
                    v = f.get("value")
                    if isinstance(v, dict):
                        return v.get("text") or ""
                    if isinstance(v, str):
                        return v
                return ""

            d = text_of("description")
            w = words(d)
            A["description"].append(w)
            A["desc_words_by_family"][fam].append(w)
            if 400 <= w <= 1000:
                A["description_band"] += 1
            if w >= 400:
                A["description_ge400"] += 1
            g8 = (c.get("gates") or {}).get("G8_words")
            if isinstance(g8, int) and g8 < 400:
                A["description_short_flag"] += 1
            ds = c.get("description_synth") or {}
            dv = ds.get("value") if isinstance(ds, dict) else None
            if isinstance(dv, dict) and dv.get("gate"):
                A["description_available"].append(dv["gate"].get("available_words") or 0)
            if w:
                A["vague_desc"] += 1 if vague_hits(d) else 0
                A["vague_desc_total"] += vague_hits(d)
                bump(A["aspects_desc"], "has_text")
                bump(A["aspects_desc"], "action_verb", starts_with_verb(d))
                bump(A["aspects_desc"], "names_literal", bool(LITERAL.search(d)))
                bump(A["aspects_desc"], "mentions_default", bool(DEFAULT.search(d)))
                bump(A["aspects_desc"], "sentence_span_backed",
                     all(s.get("sources") for s in (c.get("description", {}).get("value", {}).get("sentences") or [])))
            else:
                if len(A["empty_examples"]["description"]) < 5:
                    A["empty_examples"]["description"].append(prog)

            for key, acc in (("synopsis", "synopsis"), ("outcome", "outcome")):
                t = text_of(key)
                A[acc].append(words(t))
            ow = c.get("outcome", {}).get("value", {}) or {}
            effs = ow.get("effects") or []
            A["outcome_effects"].append(len(effs))
            if "exit" in (ow.get("text") or "").lower() and "not asserted" not in (ow.get("text") or "").lower():
                A["outcome_exit_documented"] += 1
            if ow.get("text"):
                bump(A["aspects_outcome"], "has_text")
                bump(A["aspects_outcome"], "effect_list", bool(effs))
                bump(A["aspects_outcome"], "action_verb", starts_with_verb(ow.get("text")))
            us = c.get("usage", {}).get("value", {}) or {}
            inv = us.get("invocations") or []
            A["usage_invocations"] += len(inv)
            A["usage"].append(words(us.get("text") or ""))
            if not inv:
                A["usage_without_invocation"] += 1

            for o in (c.get("options", {}).get("value") or []):
                A["option_total"] += 1
                desc = o.get("description") or ""
                wv = words(desc)
                A["option_desc"].append(wv)
                A["option_desc_per_family"][fam].append(wv)
                A["opt_words_by_family"][fam].append(wv)
                lab = o.get("label") or ""
                A["option_label_words"].append(words(lab))
                if (o.get("label_basis") or "").startswith("short-placeholder") or re.match(r"^short-", lab):
                    A["option_label_placeholder"] += 1
                else:
                    A["option_label_word"] += 1
                forms = o.get("forms") or []
                if any((f.get("style") or "") == "long" or (f.get("form") or "").startswith("--") for f in forms):
                    A["option_forms_long"] += 1
                if desc:
                    bump(A["aspects_option"], "has_text")
                    bump(A["aspects_option"], "action_verb", starts_with_verb(desc))
                    bump(A["aspects_option"], "value_kind", bool(VALUE_KIND.search(desc)))
                    bump(A["aspects_option"], "default", bool(DEFAULT.search(desc)))
                    bump(A["aspects_option"], "interaction", bool(INTERACTION.search(desc)))
                    bump(A["aspects_option"], "names_literal", bool(LITERAL.search(desc)))
                    bump(A["aspects_option"], "ge_6_words", wv >= 6)
                    bump(A["aspects_option"], "ge_4_words", wv >= 4)
                    if vague_hits(desc):
                        A["vague_option"] += 1
                    A["vague_option_words"] += words(desc)
                else:
                    bump(A["aspects_option"], "has_text", 0)
                    if len(A["empty_examples"]["option"]) < 5:
                        A["empty_examples"]["option"].append(f"{prog} {o.get('id')}")
                if wv <= 2 and len(A["one_word_examples"]["option"]) < 20:
                    A["one_word_examples"]["option"].append({"program": prog, "id": o.get("id"), "desc": desc})
                val = o.get("value")
                if isinstance(val, dict) and (o.get("arity") or "nullary") != "nullary":
                    A["option_valued"] += 1
                    vd = val.get("description") or ""
                    A["option_valued_desc"].append(words(vd))
                    A["option_valued_kind"][val.get("kind") or "none"] = A["option_valued_kind"].get(val.get("kind") or "none", 0) + 1
                    if vd.strip() == desc.strip():
                        A["option_valued_desc_same"] += 1

            for p in (c.get("positionals", {}).get("value") or []):
                A["pos_desc"].append(words(p.get("description") or ""))
            for p in (c.get("inputs", {}).get("value") or []) if isinstance(c.get("inputs"), dict) else (c.get("inputs") or []):
                A["input_desc"].append(words(p.get("description") or ""))
            for p in (c.get("outputs", {}).get("value") or []) if isinstance(c.get("outputs"), dict) else (c.get("outputs") or []):
                A["output_desc"].append(words(p.get("description") or ""))

            for e in (c.get("env_vars", {}).get("value") or []):
                A["env"] += 1
                desc = e.get("description") or ""
                wv = words(desc)
                A["env_desc_words"].append(wv)
                k = e.get("kind") or "none"
                A["env_kind"][k] = A["env_kind"].get(k, 0) + 1
                has_def = e.get("default") not in (None, "", [])
                if has_def:
                    A["env_default_nonnull"] += 1
                if desc:
                    bump(A["aspects_env"], "meaning_ge4", wv >= 4)
                    bump(A["aspects_env"], "type_stated", bool(ENV_TYPE.search(desc)) or k not in ("none", "string"))
                    bump(A["aspects_env"], "effect", bool(ENV_EFFECT.search(desc)))
                    bump(A["aspects_env"], "precedence", bool(PRECEDENCE.search(desc)))
                    bump(A["aspects_env"], "default_stated", has_def or bool(DEFAULT.search(desc)))
                    bump(A["aspects_env"], "names_literal", bool(LITERAL.search(desc)))
                    if vague_hits(desc):
                        A["vague_env"] += 1
                else:
                    if len(A["empty_examples"]["env"]) < 5:
                        A["empty_examples"]["env"].append({"program": prog, "name": e.get("name")})

            for g in (c.get("config_files", {}).get("value") or []):
                A["cfg"] += 1
                desc = g.get("description") or ""
                wv = words(desc)
                A["cfg_desc_words"].append(wv)
                if g.get("format"):
                    A["cfg_format"] += 1
                r = g.get("role") or "none"
                A["cfg_role"][r] = A["cfg_role"].get(r, 0) + 1
                if desc:
                    bump(A["aspects_cfg"], "what_read", bool(CONFIG_WHAT_READ.search(desc)) and wv >= 4)
                    bump(A["aspects_cfg"], "format", bool(g.get("format")) or bool(CONFIG_FORMAT.search(desc)))
                    bump(A["aspects_cfg"], "precedence", bool(PRECEDENCE.search(desc)))
                    bump(A["aspects_cfg"], "default", bool(DEFAULT.search(desc)))
                    bump(A["aspects_cfg"], "names_literal", bool(LITERAL.search(desc)))
                    bump(A["aspects_cfg"], "ge_4_words", wv >= 4)
                    if vague_hits(desc):
                        A["vague_cfg"] += 1
                else:
                    if len(A["empty_examples"]["cfg"]) < 5:
                        A["empty_examples"]["cfg"].append({"program": prog, "path": g.get("path")})

    def aspect_block(counts, totals, keys):
        out = {}
        for k in keys:
            out[k] = {"n": counts.get(k, 0), "pct_of_records": share(counts.get(k, 0), totals)}
        return out

    n_opts_with_text = A["aspects_option"].get("has_text", 0)
    out = {
        "meta": {
            "generated": time.strftime("%Y-%m-%dT%H:%M:%S"),
            "script": "probes/lingual/audit.py",
            "cards_dir": args.cards,
            "schema": "LINGUAL-audit-v1",
            "round": "2-R43",
            "seconds": round(time.time() - t0, 1),
            "corpus": "data/cards, all snapshots, all cards (no sampling)",
        },
        "definitions": {
            "words": r"count of \\S+ tokens",
            "action_verb": "first token in a 200-verb CLI list (probes/lingual/audit.py:ACTION_VERBS)",
            "value_kind_regex": VALUE_KIND.pattern,
            "default_regex": DEFAULT.pattern,
            "interaction_regex": INTERACTION.pattern,
            "precision_literal_regex": LITERAL.pattern,
            "config_format_regex": CONFIG_FORMAT.pattern,
            "env_effect_regex": ENV_EFFECT.pattern,
            "vague_terms": VAGUE,
            "aspect_pct_base": "records that have non-empty text in that field",
        },
        "corpus": {
            "cards": A["cards"], "snapshots": A["snapshots"],
            "options": A["option_total"], "env_records": A["env"], "config_records": A["cfg"],
        },
        "description": {
            "words": dist(A["description"]),
            "in_400_1000": A["description_band"],
            "in_400_1000_pct": share(A["description_band"], A["cards"]),
            "ge_400_pct": share(A["description_ge400"], A["cards"]),
            "g8_words_lt_400": A["description_short_flag"],
            "available_words_from_synth_gate": dist(A["description_available"]),
            "available_words_ge_400": sum(1 for x in A["description_available"] if x >= 400),
            "by_family_words": {k: dist(v) for k, v in sorted(A["desc_words_by_family"].items())},
            "aspects": aspect_block(A["aspects_desc"], A["cards"], ["has_text", "action_verb", "names_literal", "mentions_default", "sentence_span_backed"]),
            "vague_records": A["vague_desc"],
            "vague_pct": share(A["vague_desc"], A["cards"]),
        },
        "synopsis": {"words": dist(A["synopsis"])},
        "usage": {"words": dist(A["usage"]), "invocations_total": A["usage_invocations"],
                  "cards_without_invocation": A["usage_without_invocation"]},
        "outcome": {"words": dist(A["outcome"]), "effects": dist(A["outcome_effects"]),
                    "exit_documented": A["outcome_exit_documented"],
                    "exit_documented_pct": share(A["outcome_exit_documented"], A["cards"]),
                    "aspects": aspect_block(A["aspects_outcome"], A["cards"], ["has_text", "effect_list", "action_verb"])},
        "option": {
            "records": A["option_total"],
            "description_words": dist(A["option_desc"]),
            "description_words_by_family": {k: dist(v) for k, v in sorted(A["option_desc_per_family"].items())},
            "description_empty": A["option_total"] - n_opts_with_text,
            "description_empty_pct": share(A["option_total"] - n_opts_with_text, A["option_total"]),
            "label_words": dist(A["option_label_words"]),
            "label_placeholder": A["option_label_placeholder"],
            "label_word": A["option_label_word"],
            "forms_with_long": A["option_forms_long"],
            "valued": A["option_valued"],
            "valued_value_desc_words": dist(A["option_valued_desc"]),
            "valued_value_desc_same_as_option": A["option_valued_desc_same"],
            "valued_value_kind": A["option_valued_kind"],
            "aspects": aspect_block(A["aspects_option"], A["option_total"],
                                    ["has_text", "action_verb", "value_kind", "default", "interaction", "names_literal", "ge_6_words", "ge_4_words"]),
            "vague_records": A["vague_option"],
            "vague_pct_of_with_text": share(A["vague_option"], max(1, n_opts_with_text)),
            "examples_empty": A["empty_examples"]["option"],
            "examples_le2_words": A["one_word_examples"]["option"],
        },
        "positionals": {"description_words": dist(A["pos_desc"])},
        "inputs": {"description_words": dist(A["input_desc"])},
        "outputs": {"description_words": dist(A["output_desc"])},
        "env": {
            "records": A["env"], "description_words": dist(A["env_desc_words"]),
            "kind": A["env_kind"], "default_nonnull": A["env_default_nonnull"],
            "default_nonnull_pct": share(A["env_default_nonnull"], A["env"]),
            "aspects": aspect_block(A["aspects_env"], A["env"],
                                    ["meaning_ge4", "type_stated", "effect", "precedence", "default_stated", "names_literal"]),
            "vague_records": A["vague_env"], "examples_empty": A["empty_examples"]["env"],
        },
        "config": {
            "records": A["cfg"], "description_words": dist(A["cfg_desc_words"]),
            "format_nonnull": A["cfg_format"], "format_nonnull_pct": share(A["cfg_format"], A["cfg"]),
            "role": A["cfg_role"],
            "aspects": aspect_block(A["aspects_cfg"], A["cfg"],
                                    ["what_read", "format", "precedence", "default", "names_literal", "ge_4_words"]),
            "vague_records": A["vague_cfg"], "examples_empty": A["empty_examples"]["cfg"],
        },
    }
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    json.dump(out, open(args.out, "w"), indent=1)
    print("wrote", args.out, "cards", A["cards"], "secs", round(time.time() - t0, 1))


if __name__ == "__main__":
    main()
