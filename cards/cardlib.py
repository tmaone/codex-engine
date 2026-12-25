#!/usr/bin/env python3
"""cards/cardlib.py — field records for the ProgramCard builder (protocol 23, v1.0).

Shared logic used by cards/build_cards.py:
  * provenance envelopes, content-addressed source refs, record ids (protocol 23 §2.13, §3.3);
  * confidence object {score, bucket, basis, calibration, profile} (2-R31, conf-v1);
  * consensus annotation support_same_class / support_other_class (2-R29 §8.1);
  * expanded extractive description (2-R30: rule R4 length, span-exact sentences);
  * exit-status parsing, inputs/outputs/outcome/coverage enrichment;
  * validation gates G1–G8 (protocol 23 §4.6).

Deterministic only: no model, no network.  Reused parsers: probes/graph/{cardbuild,roff,helptext,labels}.py,
harvest/census_completions.py.
"""
from __future__ import annotations

import hashlib
import json
import os
import re

import cardbuild
import helptext
import labels
import roff

DATE = "2026-12-25"
BUILDER = "cards/build_cards.py"
SCHEMA_VERSION = "1.1"
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
CALIB_PATH = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CONF-calibration.json")
UNDOC_TSV = os.path.join(REPO, "docs", "2-research", "data", "program-surface",
                         "CENSUS-strings-macos-candidates.tsv")

VALUE_KINDS = list(labels.KIND_ENUM)
EFFECT_KINDS = ["stdout", "fs-read", "fs-write", "net", "process", "device", "ipc", "none"]
METHODS = ["parsed", "extracted", "inferred", "deduced", "pending"]
CONF_BUCKETS = ["high", "medium", "low"]
REVIEW = ["pending", "auto-accepted", "human-approved", "human-rejected"]
REQUIRED_FIELDS = ["program", "synopsis", "description", "description_synth", "usage", "inputs",
                   "outputs", "options", "positionals", "outcome", "references", "coverage"]
GATE_FIELDS = ["program", "synopsis", "description", "description_synth", "usage", "inputs", "outputs",
               "options", "positionals", "outcome", "references", "coverage", "disagreements",
               "config_files", "env_vars"]
OPTIONAL_FIELDS_V11 = ["config_files", "env_vars"]

PARSERS = {
    "program": "meta-identity-v1",
    "synopsis": "synopsis-v1",
    "description": "expanded-extractive-v1",
    "description_synth": "placeholder-v1",
    "usage": "synopsis-grammar-v1",
    "inputs": "io-derive-v1",
    "outputs": "io-derive-v1",
    "options": "mdoc-options-v1",
    "positionals": "operand-v1",
    "outcome": "exit-status-v1",
    "references": "see-also-v1",
    "coverage": "inventory-v1",
    "disagreements": "merge-v1",
    "undocumented_candidates": "strings-candidates-v1",
    "config_files": "op-surface-v1",
    "env_vars": "op-surface-v1",
}
MAPPINGS = {"label": labels.LABEL_MAP_VERSION, "short_label": labels.SHORT_LABEL_MAP_VERSION,
            "kind": labels.KIND_MAP_VERSION, "confidence": "conf-v1", "consensus": "consensus-annotation-v1"}

_SHA: dict[str, str] = {}


# --------------------------------------------------------------------------- hashing / envelopes
def sha_of(path: str) -> str:
    if path not in _SHA:
        try:
            _SHA[path] = hashlib.sha256(open(path, "rb").read()).hexdigest()
        except Exception:
            _SHA[path] = "0" * 64
    return _SHA[path]


def hex64(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def canon(obj) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def record_id(field: str, deps: list, versions: dict, value, sources: list) -> str:
    """protocol 23 §3.3: sha256 over (field, depends_on, parser/mapping/model versions, value, sources)."""
    payload = {"field": field, "depends_on": deps, "versions": versions, "value": value,
               "sources": [[s.get("file"), s.get("sha256"), s.get("span")] for s in sources]}
    return "sha256:" + hex64(canon(payload))


def src(kind, rel, sha, a, b, quote=None, variant=None):
    d = {"kind": kind, "file": rel, "sha256": sha, "span": [int(a), int(b)], "span_unit": "line"}
    if quote:
        d["quote"] = quote[:300]
    if variant:
        d["variant"] = variant
    return d


def prov(method, sources, confidence="high", review="auto-accepted", model=None, prompt_id=None,
         note=None, by=BUILDER, at=DATE):
    d = {"method": method, "sources": sources, "model": model, "prompt_id": prompt_id,
         "schema_version": SCHEMA_VERSION, "confidence": confidence,
         "review": {"status": review, "by": by, "at": at}}
    if note:
        d["review"]["note"] = note
    return d


def conf_detail(score, bucket, basis, calibration, profile=None):
    d = {"score": round(float(score), 4), "bucket": bucket, "basis": basis, "calibration": calibration}
    if profile is not None:
        d["profile"] = profile
    return d


def attach_confidence(p: dict, detail: dict) -> dict:
    """Keep provenance.confidence (schema enum = bucket) and add the 2-R31 numeric object."""
    p["confidence"] = detail["bucket"]
    p["confidence_detail"] = detail
    return p


def norm_ws(s: str) -> str:
    return re.sub(r"\s+", " ", s or "").strip()


# --------------------------------------------------------------------------- implementation class
def class_of(meta: dict) -> str:
    """Implementation class from owner / real_path evidence only (2-R29 §2, never guessed)."""
    owner = (meta.get("owner") or "")
    rp = (meta.get("real_path") or "")
    blob = f"{owner} {rp}".lower()
    if "busybox" in blob:
        return "busybox"
    if "rust-coreutils" in blob or "/cargo/bin/coreutils" in rp.lower():
        return "uutils"
    if "bsdtar" in blob or "libarchive" in blob:
        return "bsd"
    if owner.startswith("com.apple"):
        return "bsd"
    if "gawk" in blob:
        return "gawk"
    if "mawk" in blob:
        return "mawk"
    if "coreutils" in blob or "util-linux" in blob or "findutils" in blob or blob.startswith("tar") or "gnu" in blob:
        return "gnu"
    return "unknown"


# --------------------------------------------------------------------------- confidence (2-R31)
class Conf:
    """2-R31 evidence-profile lookup with the logistic-v2 fallback, per platform."""

    def __init__(self, path: str = CALIB_PATH):
        c = json.load(open(path))
        self.base, self.table, self.weights = {}, {}, {}
        for p, v in c["platforms"].items():
            self.base[p] = v.get("baseline_rate", 0.5)
            self.table[p] = {row["profile"]: (row["hit"], row["n"]) for row in v.get("profile_table", [])}
            self.weights[p] = v.get("weights_v2") or v.get("weights")

    @staticmethod
    def profile_key(feat: dict) -> str:
        parts = []
        if feat.get("in_man"):
            parts.append("man")
        if feat.get("in_help"):
            parts.append("help")
        if feat.get("in_comp"):
            parts.append("comp")
        if feat.get("in_mopt"):
            parts.append("mandoc_opt")
        return "+".join(parts) if parts else "none"

    def score(self, platform: str, feat: dict, cons_k: int, fam_n: int):
        key = self.profile_key(feat)
        base = self.base.get(platform, 0.5)
        t = self.table.get(platform, {}).get(key)
        if t and t[1] >= 30:
            s = (t[0] + 5 * base) / (t[1] + 5)
            return round(min(max(s, 0.0), 1.0), 4), f"conf-v1:{platform}:profile", key
        w = self.weights.get(platform) or self.weights.get("macos")
        terms, caps = w["terms"], w["caps"]
        docs_sources = min(feat.get("in_man", 0) + feat.get("in_help", 0), 2)
        x = (w["intercept"]
             + terms.get("docs_sources", 0) * docs_sources / caps.get("docs_sources", 2)
             + terms.get("in_comp", 0) * feat.get("in_comp", 0)
             + terms.get("in_mopt", 0) * feat.get("in_mopt", 0)
             + terms.get("parsed", 0) * feat.get("parsed", 0)
             + terms.get("has_desc", 0) * feat.get("has_desc", 0)
             + terms.get("arity", 0) * feat.get("arity", 0)
             + terms.get("cons_k", 0) * min(cons_k, caps.get("cons_k", 6)) / caps.get("cons_k", 6)
             + terms.get("fam_n", 0) * min(fam_n, caps.get("fam_n", 9)) / caps.get("fam_n", 9))
        s = 1.0 / (1.0 + pow(2.718281828459045, -x))
        calib = f"conf-v1:{platform}:logistic" + (":linux-provisional" if platform == "linux" else "")
        return round(float(s), 4), calib, key

    @staticmethod
    def bucket(score: float) -> str:
        if score >= 0.65:
            return "high"
        if score >= 0.40:
            return "medium"
        return "low"


# --------------------------------------------------------------------------- sentences / spans
def split_sentences(text: str, lmap: list[int], min_chars: int = 12):
    out = []
    if not text:
        return out
    last = 0
    cuts = []
    for m in re.finditer(r"(?<=[.!?])\s+(?=[A-Z(\"'`])", text):
        cuts.append((last, m.start()))
        last = m.start()
    cuts.append((last, len(text)))
    for a, b in cuts:
        seg = text[a:b].strip()
        if len(seg) < min_chars:
            continue
        lead = len(text[a:b]) - len(text[a:b].lstrip())
        a2, b2 = a + lead, a + lead + len(seg)
        lines = [lmap[i] for i in range(a2, min(b2, len(lmap))) if i < len(lmap)]
        if not lines:
            lines = [lmap[min(a, len(lmap) - 1)]] if lmap else [1]
        out.append({"text": seg, "span": [min(lines), max(lines)]})
    return out


def render_span(ctx: dict, a: int, b: int) -> str:
    """Re-render the source lines [a, b] of the primary doc (man roff render or raw help text)."""
    pg = ctx.get("pg")
    if pg is not None and ctx.get("man_rel"):
        try:
            t, _ = pg.render(a, b)
            return norm_ws(t)
        except Exception:
            return ""
    lines = (ctx.get("help_text") or "").splitlines()
    return norm_ws(" ".join(lines[max(0, a - 1):max(0, b)]))


def verify_span(ctx: dict, sentence: str, a: int, b: int):
    """Check the sentence is contained in the rendered span; widen by up to 2 lines if not."""
    target = norm_ws(sentence)
    if not target:
        return False, a, b
    n_lines = ctx.get("man_lines") or len((ctx.get("help_text") or "").splitlines())
    for pad in (0, 1, 2):
        a2, b2 = max(1, a - pad), min(max(1, n_lines), b + pad)
        if target in render_span(ctx, a2, b2):
            return True, a2, b2
    return False, a, b


# --------------------------------------------------------------------------- description (2-R30)
DESC_SECTIONS = ["DESCRIPTION", "OPTIONS", "ENVIRONMENT", "FILES", "EXIT STATUS", "NOTES", "EXAMPLES",
                 "OPERANDS", "COMMANDS", "ARGUMENTS", "DIAGNOSTICS", "RETURN VALUE"]


def _pool_man(pg, ctx, man_rel, man_sha):
    pool = []
    seen = set()
    for secname in DESC_SECTIONS:
        sec = pg.section(secname)
        if not sec:
            continue
        t, lm = pg.render(sec[0], sec[1])
        for s in split_sentences(t, lm):
            key = norm_ws(s["text"]).lower()
            if key in seen:
                continue
            if len(s["text"].split()) > 200:
                continue  # unpunctuated table blob, not a sentence
            seen.add(key)
            pool.append({"text": s["text"], "span": s["span"], "section": secname})
    return pool


def _pool_help(help_text, help_rel, help_sha):
    pool = []
    seen = set()
    lmap = []
    for i, line in enumerate(help_text.splitlines(), 1):
        lmap.extend([i] * (len(line) + 1))
    t = " ".join(help_text.splitlines())
    # the lmap above is approximate after joining; rebuild from joined text
    lmap = []
    for i, line in enumerate(help_text.splitlines(), 1):
        s = " ".join(line.split())
        if s:
            lmap.extend([i] * (len(s) + 1))
    t = " ".join(" ".join(l.split()) for l in help_text.splitlines() if l.strip())
    for s in split_sentences(t, lmap):
        key = norm_ws(s["text"]).lower()
        if key in seen:
            continue
        if len(s["text"].split()) > 200:
            continue
        seen.add(key)
        pool.append({"text": s["text"], "span": s["span"], "section": "HELP"})
    return pool


def expanded_description(ctx: dict, card: dict):
    """Build description value + provenance per 2-R30: expanded extractive, rule R4 length."""
    pg, hlp = ctx.get("pg"), ctx.get("hlp")
    man_rel, man_sha, man_lines = ctx.get("man_rel"), ctx.get("man_sha"), ctx.get("man_lines") or 0
    help_rel, help_sha, help_text = ctx.get("help_rel"), ctx.get("help_sha"), ctx.get("help_text") or ""
    sentences, pool, kind = [], [], None
    if pg is not None and man_rel:
        pool = _pool_man(pg, ctx, man_rel, man_sha)
        kind = "man"
    if len(pool) < 3 and help_text:
        hp = _pool_help(help_text, help_rel, help_sha)
        if hp:
            # help is used only when the man pool is absent/thin, or to top up the same pool
            pool = pool + hp if pool else hp
            kind = kind or "help"
    if not pool:
        # fallback: synopsis sentences (whatis / package summary / NAME / help prose)
        for s in card["synopsis"]["value"]["sentences"]:
            if norm_ws(s.get("text", "")):
                pool.append({"text": s["text"], "span": None, "section": "SYNOPSIS",
                             "sources": s.get("sources", [])})
        kind = "synopsis"
    available = sum(len(p["text"].split()) for p in pool)
    target = min(max(int((available + 50) // 100) * 100, 400), 1000)
    effective = min(target, available)
    wc = 0
    used = []
    for p in pool:
        n = len(p["text"].split())
        if n < 3:
            continue
        if wc + n > 1000 and wc > 0:
            break
        if wc >= effective and wc > 0:
            break
        if p.get("span") is None:
            # synopsis fallback: keep its own sources
            srcs = p.get("sources") or []
            if not srcs:
                continue
            used.append({"text": p["text"], "sources": srcs, "span_exact": True, "section": p["section"]})
            wc += n
            continue
        a, b = p["span"]
        ok, a2, b2 = verify_span(ctx, p["text"], a, b)
        if not ok:
            continue
        if kind == "man" or (kind is None and man_rel):
            s = src("man", man_rel, man_sha, a2, b2)
        else:
            s = src("help", help_rel, help_sha, a2, b2)
        used.append({"text": p["text"], "sources": [s], "span_exact": True, "section": p["section"]})
        wc += n
        if wc >= effective:
            break
    text = " ".join(s["text"] for s in used)
    words = len(text.split())
    short = available < 400
    n_used = len(used)
    if not used:
        used = [{"text": "", "sources": []}]  # schema: sentences minItems 1; pending placeholder only
    value = {"text": text, "sentences": used, "words": words, "available_words": available,
             "target_words": target, "effective_words": effective, "short_of_target": bool(short),
             "length_rule": "R4: clamp(round100(available_words),400,1000) (2-R30 §7)"}
    if n_used:
        files = {}
        for s in used:
            for so in s["sources"]:
                k = (so["file"], so["sha256"])
                a, b = so["span"]
                if k in files:
                    files[k] = [min(files[k][0], a), max(files[k][1], b)]
                else:
                    files[k] = [a, b]
        srcs = []
        for (f, sh), (a, b) in sorted(files.items()):
            if f.startswith("os/"):
                kd = "whatis" if "whatis" in f else "pkgdesc"
            elif "/man/" in f or f.startswith("man/"):
                kd = "man"
            elif "/help/" in f or f.startswith("help/"):
                kd = "help"
            elif "/completions/" in f or f.startswith("completions/"):
                kd = "completions"
            else:
                kd = "man" if ctx.get("man_rel") and f == ctx.get("man_rel") else "derived"
            srcs.append(src(kd, f, sh, a, b))
        note = ("expanded extractive (protocol 23 §2.3 section order, 2-R30 rule R4): verbatim sentences, "
                f"span-exact; available_words={available} target={target} short_of_target={short}")
        p = prov("extracted", srcs, confidence="high", note=note)
        p["confidence_detail"] = conf_detail(1.0, "high", ["span-backed"], "rule-v1")
    else:
        p = prov("pending", [], confidence="low", review="pending",
                 note="no eligible documentation text in the snapshot (no man, help, whatis or package summary)")
        p["confidence_detail"] = conf_detail(0.0, "low", [], "rule-v1")
    return value, p


# --------------------------------------------------------------------------- exit status / outcome
def parse_exit_status(pg, man_rel, man_sha):
    """Documented exit-status map from the EXIT STATUS section (mdoc .It / man .TP blocks)."""
    if pg is None:
        return {}, []
    sec = pg.section("EXIT STATUS")
    if not sec:
        return {}, []
    a, b = sec
    out, srcs = {}, []
    for blk in pg.blocks:
        if not (a <= blk["tag_start"] <= b):
            continue
        if blk["kind"] == "it":
            tag = roff.render_mdoc(blk["tag_raw"].split(), pg.nm)
        else:
            tag = roff.render_tag_line(blk["tag_raw"], pg.nm)
        tag = norm_ws(tag)
        m = re.match(r"^(?:exit\s+)?(\d{1,3})$", tag)
        if not m:
            continue
        code = m.group(1)
        body, _ = pg.render(blk["body_start"], blk["body_end"]) if blk["body_end"] >= blk["body_start"] else ("", [])
        body = norm_ws(body)[:240]
        if body:
            out.setdefault(code, body)
            srcs.append(src("man", man_rel, man_sha, blk["tag_start"], blk["body_end"]))
    if not out:
        t, lm = pg.render(a, b)
        for line in re.split(r"\s{2,}|\n", t):
            m = re.match(r"^\s*(\d{1,3})\s+(.{4,})$", line)
            if m:
                out.setdefault(m.group(1), norm_ws(m.group(2))[:240])
        if out:
            srcs.append(src("man", man_rel, man_sha, a, b))
    return out, srcs


def build_outcome(card, ctx):
    man_rel, man_sha = ctx.get("man_rel"), ctx.get("man_sha")
    exit_status, xs = parse_exit_status(ctx.get("pg"), man_rel, man_sha)
    inputs, outputs, options = card["inputs"]["value"], card["outputs"]["value"], card["options"]["value"]
    effects = []
    if any(o.get("destination") == "stdout" for o in outputs):
        effects.append({"kind": "stdout", "description": "Primary output is written to standard output."})
    if inputs or any((o.get("value") or {}).get("kind") in ("file", "dir", "path") for o in options):
        effects.append({"kind": "fs-read", "description": "Reads the named input files or directories when present."})
    if any(o["label"] in ("output-file", "in-place") or (o.get("value") or {}).get("kind") == "file" and o["label"].startswith("output")
           for o in options):
        effects.append({"kind": "fs-write", "description": "Writes an output file (or modifies files in place) when the output option is used."})
    if not effects:
        effects.append({"kind": "none", "description": "No side effect could be derived from the documents."})
    parts = []
    if effects and effects[0]["kind"] == "stdout":
        parts.append("Runs and writes its primary output to standard output.")
    else:
        parts.append("Runs as documented.")
    if exit_status:
        parts.append("Documented exit statuses: " + ", ".join(sorted(exit_status, key=lambda x: (len(x), x))) + ".")
    else:
        parts.append("No exit-status section is documented; exit behaviour is not asserted.")
    value = {"extensible": True, "text": " ".join(parts), "effects": effects}
    if exit_status:
        value["exit_status"] = exit_status
    srcs = list(xs)
    if man_rel and not srcs:
        srcs = [src("man", man_rel, man_sha, 1, ctx.get("man_lines") or 1)]
    if not srcs:
        srcs = [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
    p = prov("deduced" if (exit_status or effects) else "inferred", srcs,
             confidence="medium" if exit_status else "low",
             note="exit_status parsed from EXIT STATUS blocks; effects deduced from inputs/outputs/option labels")
    p["confidence_detail"] = conf_detail(0.6 if exit_status else 0.3, "medium" if exit_status else "low",
                                         ["exit-status"] if exit_status else ["label-rule"], "rule-v1")
    return {"value": value, "provenance": p}


# --------------------------------------------------------------------------- inputs / outputs
def _first_sentence_with(card, pattern):
    for s in card["description"]["value"]["sentences"]:
        if re.search(pattern, s["text"], re.I):
            return s
    for s in card["synopsis"]["value"]["sentences"]:
        if re.search(pattern, s["text"], re.I):
            return s
    return None


def build_inputs(card, ctx):
    out = []
    for p in card["positionals"]["value"]:
        var = p["input_variables"][0] if p.get("input_variables") else p["name"]
        out.append({"name": var, "label": p["label"], "description": p.get("description", ""), "kind": p["kind"],
                    "required": p["required"], "assumed": False,
                    "bindings": [{"variable": var, "role": "input", "semantic_type": p["kind"]}],
                    "provenance": p["provenance"]})
    names = {i["name"] for i in out}
    # standard input (assumed, not named on the command line)
    s = _first_sentence_with(card, r"standard input")
    if s and "standard-input" not in names:
        out.append({"name": "standard-input", "label": "standard input",
                    "description": s["text"], "kind": "data", "required": False, "assumed": True,
                    "bindings": [{"variable": "standard-input", "role": "input", "semantic_type": "data"}],
                    "provenance": prov("extracted", s["sources"], confidence="high")})
        names.add("standard-input")
    # environment variables from ENVIRONMENT .It Ev blocks (prototype already added them)
    for i in card["inputs"]["value"]:
        if i["name"] in names:
            continue
        if not i.get("assumed"):
            continue
        item = dict(i)
        item["bindings"] = [{"variable": item["name"], "role": "config", "semantic_type": item.get("kind", "text")}]
        if item.get("provenance"):
            item["provenance"] = attach_confidence(item["provenance"],
                                                  conf_detail(0.6, "medium", ["man"], "rule-v1"))
        out.append(item)
        names.add(item["name"])
    return out


def build_outputs(card, ctx):
    man_rel, man_sha = ctx.get("man_rel"), ctx.get("man_sha")
    out = []
    s = _first_sentence_with(card, r"standard output")
    if s:
        desc, p = s["text"], prov("extracted", s["sources"], confidence="high")
    else:
        desc = "Primary output written to standard output."
        srcs = [src("man", man_rel, man_sha, 1, ctx.get("man_lines") or 1)] if man_rel else \
               [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
        p = prov("inferred", srcs, confidence="low")
    out.append({"name": "standard-output", "label": "standard output", "destination": "stdout",
                "description": desc, "kind": "data", "required": True, "assumed": True,
                "bindings": [{"variable": "standard-output", "role": "output", "semantic_type": "data"}],
                "provenance": attach_confidence(p, conf_detail(0.7 if s else 0.3, "medium" if s else "low",
                                                               ["sentence"] if s else ["rule"], "rule-v1"))})
    for o in card["options"]["value"]:
        if o["label"] in ("output-file", "in-place") or \
                ((o.get("value") or {}).get("kind") == "file" and o["label"].startswith("output")):
            out.append({"name": o["label"], "label": o["label"], "destination": "file",
                        "description": o.get("description") or f"Output file named by {o['forms'][0]['form']}.",
                        "kind": "file", "required": False, "assumed": False,
                        "bindings": [{"variable": o["label"], "role": "output", "semantic_type": "file"}],
                        "provenance": prov("inferred", o["provenance"]["sources"][:1] or
                                           [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])],
                                           confidence="low", note="output file derived from option label")})
            break
    return out


# --------------------------------------------------------------------------- positionals (SYNOPSIS)
OPERAND_WORDS = {"file", "files", "dir", "directory", "path", "archive", "pattern", "patterns",
                 "string", "name", "source", "dest", "target", "url", "command", "script",
                 "user", "group", "host", "expression", "regexp", "template", "operand", "operands",
                 "field", "fields", "key", "keys", "line", "lines", "word", "words", "text", "texts",
                 "program", "args", "argument", "arguments", "num", "number", "count", "size", "port"}
PLACEHOLDER_STOP = {"OPTION", "OPTIONS", "ARG", "ARGS", "OPTS", "USAGE"}


def derive_positionals(card, ctx, name):
    """Operand tokens from the primary SYNOPSIS / usage line when the prototype found none."""
    lines = []
    pg = ctx.get("pg")
    if pg is not None and ctx.get("man_rel"):
        syn_text, _ = pg.synopsis()
        lines += [l.strip() for l in syn_text.splitlines() if l.strip()]
    if ctx.get("hlp"):
        lines += list(ctx["hlp"].get("usage") or [])
    if not lines:
        return []
    primary = lines[0]
    parts = re.split(r"(?<!^)(?=\b%s\b)" % re.escape(name), primary)
    if len(parts) > 1:
        primary = parts[0]
    s = re.sub(r"^usage:\s*", "", primary, flags=re.I)
    s = re.sub(r"^\s*\S*/%s\b" % re.escape(name), " ", s)
    s = s.replace(f"{name} ", " ", 1)
    s = re.sub(r"\{[^}]*\}", " ", s)
    s = re.sub(r"\([^)]*\)", " ", s)
    s = re.sub(r"\[OPTIONS?\]\.*", " ", s)
    s = re.sub(r"\[-\S+\]", " ", s)
    s = re.sub(r"\[--\S+\]", " ", s)
    s = re.sub(r"(?<!\S)-[A-Za-z0-9](?:\s+[A-Z][A-Z0-9_<>]*)?", " ", s)
    s = re.sub(r"(?<!\S)--[A-Za-z][-\w]*(?:[= ]\S+)?", " ", s)
    found = []
    blob = ctx.get("doc_blob") or ""
    blob_l = blob.lower()
    for tok in s.split():
        raw = tok
        bracketed = raw.startswith("[")
        t = raw.strip("[]|,;")
        many = t.endswith("...") or t.endswith("\u2026")
        t = t.rstrip(".\u2026").strip("[]|,;")
        if not t or t.startswith("-"):
            continue
        m = re.match(r"^([A-Za-z][\w.-]*)$", t)
        if not m:
            continue
        nm = m.group(1)
        if len(nm) > 24 or (nm not in blob and nm.lower() not in blob_l):
            continue  # G1: operand name must occur in the decoded document text
        is_upper = nm.isupper() and len(nm) >= 2 and nm not in PLACEHOLDER_STOP
        is_word = nm.lower() in OPERAND_WORDS
        if not (is_upper or is_word):
            continue
        if nm in [f[0] for f in found]:
            continue
        found.append((nm, many, bracketed))
    out = []
    man_rel, man_sha = ctx.get("man_rel"), ctx.get("man_sha")
    help_rel, help_sha = ctx.get("help_rel"), ctx.get("help_sha")
    if man_rel and pg is not None and pg.section("SYNOPSIS"):
        a, b = pg.section("SYNOPSIS")
        srcs = [src("man", man_rel, man_sha, a, b)]
    elif help_rel:
        srcs = [src("help", help_rel, help_sha, 1, 1)]
    else:
        srcs = [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
    for order, (nm, many, bracketed) in enumerate(found[:4], 1):
        label = nm.lower() if nm.isupper() else nm
        kind = labels.kind_for(nm, label)
        if kind not in VALUE_KINDS or kind == "text":
            kind = "file" if label.startswith(("file", "archive")) else ("dir" if label.startswith("dir") else "other")
        var = label
        out.append({"name": nm, "label": label, "description": "", "kind": kind,
                    "required": (not bracketed) and not many, "arity": "many" if many else "one",
                    "order": order, "input_variables": [var], "output_variables": [],
                    "provenance": prov("deduced", srcs, confidence="low",
                                       note="operand token from the primary SYNOPSIS/usage line (operand-usage-v1)")})
    return out


def enrich_positionals(card, ctx, name=None):
    if not card["positionals"]["value"] and name:
        card["positionals"]["value"] = derive_positionals(card, ctx, name)
    for p in card["positionals"]["value"]:
        var = p["input_variables"][0] if p.get("input_variables") else p["name"]
        p["bindings"] = [{"variable": var, "role": "input", "semantic_type": p["kind"]}]
        if not p.get("description"):
            s = _first_sentence_with(card, r"\b%s\b" % re.escape(p["name"]))
            if s:
                p["description"] = s["text"]
                p["provenance"]["method"] = "extracted"
                p["provenance"]["sources"] = p["provenance"].get("sources", []) + s["sources"]
    return card["positionals"]["value"]


# --------------------------------------------------------------------------- coverage
def build_coverage(card, ctx, syn, name, snapshot, snap_dir, prog_dir):
    meta = ctx["meta"]
    man_rel, man_sha = ctx.get("man_rel"), ctx.get("man_sha")
    help_rel, help_sha = ctx.get("help_rel"), ctx.get("help_sha")
    man_files = (meta.get("docs") or {}).get("man") or []
    comp_files_meta = (meta.get("docs") or {}).get("completions") or []
    sub_root = os.path.join(prog_dir, "sub")
    sub_files = []
    if os.path.isdir(sub_root):
        for r, _, fs in os.walk(sub_root):
            for f in sorted(fs):
                if f.endswith((".out", ".err")):
                    sub_files.append(os.path.relpath(os.path.join(r, f), prog_dir).replace("\\", "/"))
    help_dir = os.path.join(prog_dir, "help")
    n_help = len([f for f in os.listdir(help_dir) if f.endswith((".out", ".err"))]) if os.path.isdir(help_dir) else 0
    lookup = syn.lookup(name, meta.get("owner"))
    lk = None
    if lookup:
        kind, text, sfile, line = lookup
        rel = os.path.relpath(sfile, snap_dir).replace("\\", "/")
        lk = {"kind": kind, "rel": rel, "line": line, "text": text, "sha": sha_of(sfile)}

    def cov(present, count=None, files=None, notes=None):
        d = {"present": bool(present)}
        if count is not None:
            d["count"] = int(count)
        if files:
            d["files"] = files
        if notes:
            d["notes"] = notes
        return d

    value = {
        "man": cov(bool(man_rel), len(man_files) or (1 if man_rel else 0),
                   ([man_rel if man_rel.startswith("programs/") else f"programs/{name}/{man_rel}"] if man_rel else []) +
                   [f"programs/{name}/{m}" for m in man_files[:4]] or None),
        "help": cov(bool(help_rel), n_help, [f"programs/{name}/{help_rel}"] if help_rel else None),
        "subhelp": cov(bool(sub_files), len(sub_files), [f"programs/{name}/{s}" for s in sub_files[:4]] or None),
        "completions": cov(bool(comp_files_meta or ctx.get("comp_files")), len(comp_files_meta or ctx.get("comp_files") or []),
                           [f"programs/{name}/{c}" for c in comp_files_meta[:4]] or None),
        "info": cov(bool((meta.get("docs") or {}).get("info")), None, None,
                    None if (meta.get("docs") or {}).get("info") else "no info page captured in the snapshot"),
        "docdir": cov(bool((meta.get("docs") or {}).get("doc_dir")), None, None,
                      (meta.get("docs") or {}).get("doc_dir")),
        "whatis": cov(bool(lk and lk["kind"] == "whatis"), 1 if (lk and lk["kind"] == "whatis") else None,
                      [lk["rel"]] if (lk and lk["kind"] == "whatis") else None,
                      f"line {lk['line']}: {lk['text'][:120]}" if (lk and lk["kind"] == "whatis") else None),
        "pkgdesc": cov(bool(lk and lk["kind"] == "pkgdesc"), 1 if (lk and lk["kind"] == "pkgdesc") else None,
                       [lk["rel"]] if (lk and lk["kind"] == "pkgdesc") else None,
                       lk["text"][:160] if (lk and lk["kind"] == "pkgdesc") else None),
    }
    srcs = [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]
    if man_rel:
        srcs.append(src("man", man_rel, man_sha, 1, ctx.get("man_lines") or 1))
    if help_rel:
        srcs.append(src("help", help_rel, help_sha, 1, 1))
    p = prov("parsed", srcs, confidence="high", note="dataset inventory (meta.json docs, snapshot dirs, whatis/pkg desc index)")
    p["confidence_detail"] = conf_detail(1.0, "high", ["dataset-meta"], "rule-v1")
    return {"value": value, "provenance": p}


# --------------------------------------------------------------------------- operational surface (2-R41)
# config_files[] (§2.14) and env_vars[] (§2.15): the configuration files/directories a program
# reads or expects and the environment variables it honours.  Deterministic only, in evidence
# order: (a) man ENVIRONMENT section blocks, (b) man FILES section blocks, (c) inline env
# mentions in man/help text, (d) a help-capture ENVIRONMENT block.  A structured source always
# beats an inline mention of the same name (a help ENVIRONMENT block replaces an inline item).
ENV_NAME_RE = re.compile(r"^[A-Z][A-Z0-9_]{1,}$")
ENV_STOP = {"TODO", "NOTE", "SEE", "AND", "OR", "THE", "NULL", "TRUE", "FALSE", "YES", "NO", "ON",
            "OFF", "NONE", "ALL", "HELP", "NAME", "VALUE", "TYPE", "DESCRIPTION", "OPTIONS", "USAGE"}
ENV_SECTION_NAMES = {"ENVIRONMENT", "ENVIRONMENT VARIABLES", "ENVIRONMENT VARIABLE"}
FILE_SECTION_NAMES = {"FILES", "FILES AND DIRECTORIES", "FILES & FOLDERS"}
ENV_DESC_MAX = 320
CFG_DESC_MAX = 360
CFG_SKIP = {"/", "/."}
CFG_EXT_FORMAT = {"ini": "ini", "cfg": "conf", "cnf": "conf", "conf": "conf", "json": "json",
                  "yaml": "yaml", "yml": "yaml", "toml": "toml", "xml": "xml"}
CFG_BASE_FORMAT = {"ssh_config": "ssh_config", "sshd_config": "sshd_config", "sudoers": "sudoers",
                   "hosts": "plain", "passwd": "plain", "group": "plain", "fstab": "fstab",
                   "crontab": "crontab", "exports": "exports", "resolv.conf": "plain",
                   "host.conf": "plain", "nsswitch.conf": "plain", "protocols": "plain",
                   "services": "plain"}


def _norm_section_name(key: str) -> str:
    """Section name without roff comments (`.Sh FILES \\" FILE USED ...` has a trailing comment)."""
    k = key.split('\\"')[0]
    k = k.replace("\\#", " ")
    return norm_ws(k).upper()


def _ops_sections(pg):
    """(env_sections, file_sections): [(name, (a, b))] matched by normalised section name."""
    env, files = [], []
    for key, span in pg.sections.items():
        k = _norm_section_name(key)
        if k in ENV_SECTION_NAMES:
            env.append((k, span))
        elif k in FILE_SECTION_NAMES:
            files.append((k, span))
    return env, files


def _tag_of(pg, blk: dict) -> str:
    if blk["kind"] == "it":
        t = roff.render_mdoc(blk["tag_raw"].split(), pg.nm)
    else:
        t = roff.render_tag_line(blk["tag_raw"], pg.nm)
    return norm_ws(t)


_IP_MACRO = re.compile(r"^\.IP\b")
_IP_STOP = re.compile(r"^\.(IP|TP|PP|P|LP|SH|SS|nf|fi|RS|RE|sp|br|Pp)\b")


def _render_ip_tag(tag_raw: str, nm: str) -> str:
    s = tag_raw.strip()
    if s[:1] in ("\"", "'"):
        s = s.strip("\"'")
    if s.startswith("."):
        return norm_ws(roff.render_tag_line(s, nm))
    return norm_ws(roff.unescape(s).replace('"', ""))


def _ip_blocks(pg, a: int, b: int) -> list[dict]:
    """man(7) `.IP NAME` list items inside a section range (less, find, curl, ... use .IP for
    ENVIRONMENT/FILES entries, not .TP).  The roff reader's block list stays untouched; this is a
    local scan so the option parser's blocks do not change."""
    out = []
    lines = pg.lines
    i = a
    while i <= b:
        raw = lines[i - 1]
        if not _IP_MACRO.match(raw):
            i += 1
            continue
        arg = raw[3:].strip()
        tag_line = i
        if arg:
            tag_raw = arg
            j = i + 1
        else:
            j = i + 1
            while j <= b and not lines[j - 1].strip():
                j += 1
            tag_raw = lines[j - 1] if j <= b else ""
            tag_line = j
            j += 1
        body_start = j
        k = j
        while k <= b and not _IP_STOP.match(lines[k - 1]):
            k += 1
        body_end = k - 1
        while body_end > body_start and not lines[body_end - 1].strip():
            body_end -= 1
        out.append({"kind": "ip", "tag_raw": tag_raw, "tag_text": _render_ip_tag(tag_raw, pg.nm),
                    "tag_start": tag_line, "tag_end": tag_line, "body_start": body_start,
                    "body_end": body_end})
        i = max(k, i + 1)
    return out


def _section_blocks(pg, a: int, b: int) -> list[dict]:
    """Blocks of a section: .It/.TP blocks from the roff reader plus .IP items of the same range."""
    out = []
    for blk in pg.blocks:
        if a <= blk["tag_start"] <= b:
            out.append(blk)
    have = {blk["tag_start"] for blk in out}
    for blk in _ip_blocks(pg, a, b):
        if blk["tag_start"] not in have:
            out.append(blk)
    out.sort(key=lambda x: x["tag_start"])
    return out


def _block_desc(pg, blk: dict, max_chars: int = ENV_DESC_MAX, max_sent: int = 3):
    """1–3 sentences of the block body rendered to plain text; None when the block has no prose."""
    if blk["body_end"] < blk["body_start"]:
        return None
    body, lmap = pg.render(blk["body_start"], blk["body_end"])
    body = norm_ws(body)
    if not body:
        return None
    sents = split_sentences(body, lmap, min_chars=8)
    out = " ".join(s["text"] for s in sents[:max_sent]) if sents else body
    out = norm_ws(out)[:max_chars]
    return out or None


# lower-case variables accepted by name: the `http_proxy` convention only (2-R41); every other
# lower-case tag in an ENVIRONMENT section is prose or a sub-key, not a variable name
LCASE_ENV = {"http_proxy", "https_proxy", "ftp_proxy", "no_proxy", "all_proxy", "socks_proxy"}


def _env_names_from_tag(tag: str) -> list[str]:
    """Variable names in a block tag: `VAR`, `VAR1, VAR2`, `MANPAGER , PAGER`, `VAR (since glibc 2.4)`,
    `ALL_PROXY [protocol://]<host>[:port]` (a value placeholder may follow the name)."""
    t = re.split(r"\s+\(", tag)[0]
    names = []
    for part in re.split(r"[,;]|\s+or\s+|\s+and\s+", t):
        p = part.strip().strip("\"'`[],:.").strip()
        if " " in p:
            head, rest = p.split(None, 1)
            if rest.lstrip().startswith(("<", "[", "(")) or "<" in rest:
                p = head
            else:
                continue
        if (ENV_NAME_RE.match(p) or p in LCASE_ENV) and p not in ENV_STOP and p not in names:
            names.append(p)
    return names


def _path_ok(p: str) -> bool:
    if not p or len(p) < 3 or len(p) > 200 or " " in p:
        return False
    if p.startswith("-") or re.match(r"^[a-z]+://", p) or "|" in p and not re.search(r"\([^)]*\|[^)]*\)", p):
        return False
    if p in CFG_SKIP:
        return False
    if p.startswith(("/", "~", "$", "%")) or p.startswith("FILE:"):
        return True
    if re.match(r"^[A-Z][A-Z0-9_]*/", p):          # a $VAR-style template written without the $
        return True
    if "/" in p and re.search(r"\.[A-Za-z0-9]{1,10}$", p):   # relative path with an extension
        return True
    return False


def _config_paths_from_tag(tag: str) -> list[str]:
    t = tag.replace("\\*", "").replace("\\:", "").strip()   # \* string prefix, \: zero-width break
    t = re.split(r"\s+\(", t)[0]
    out = []
    for part in re.split(r",\s+", t):
        p = part.strip().strip("\"'`").rstrip(",;:.")
        p = re.sub(r"^\./", "./", p)
        if _path_ok(p) and p not in out:
            out.append(p)
    return out


def _env_kind(desc):
    d = (desc or "").lower()
    if not d:
        return "other"
    if re.search(r"\b(path|paths|filename|file|directory|directories|dir|location of)\b", d):
        return "path"
    if re.search(r"(set to (?:1|0|true|false|yes|no)|if set\b|when set\b|whether to|enables?\b|disabled?\b|"
                 r"boolean|non-?zero|true or false)", d):
        return "bool"
    if re.search(r"\b(number of|integer|how many|maximum number|minimum number)\b", d):
        return "number"
    if re.search(r"\bone of\b", d):
        return "enum"
    if re.search(r"\b(list of|colon-separated|comma-separated|semicolon-separated|space-separated|"
                 r"whitespace-separated|colon-delimited|comma-delimited|space-delimited|a list)\b", d):
        return "list"
    return "string"


def _env_default(desc):
    if not desc:
        return None
    val = r"[`'\"]?([A-Za-z0-9_./:~$*+-]{1,60})"
    for pat in (r"defaults? to\s+" + val,
                r"default(?:s)?\s*[:=]\s*" + val,
                r"if unset[^.]{0,80}?\b(?:uses?|assumed to be|becomes|is)\s+" + val):
        m = re.search(pat, desc, re.I)
        if m:
            return m.group(1).rstrip(".,;:")
    return None


def _env_values(kind, desc):
    if kind != "enum" or not desc:
        return None
    m = re.search(r"one of\s+(.{3,140}?)(?:[.;]|$)", desc, re.I)
    if not m:
        return None
    vals = [v.strip(" `'\"(),") for v in re.split(r",|\bor\b|\|", m.group(1))]
    vals = [v for v in vals if v and len(v) <= 24]
    return vals or None


def _config_kind(path, desc):
    if "*" in path or "?" in path or "[" in path or "%" in path or re.search(r"\([^)]*\|[^)]*\)", path):
        return "glob"
    if path.endswith("/"):
        return "dir"
    d = desc or ""
    # a description that says "this directory" / "a directory containing ..." makes it a directory;
    # a passing mention ("the user's home directory is on NFS") does not
    if re.search(r"\b(this|the) (is a |is the )?directory\b|^\s*a directory\b|\bdirectory (containing|in which|that|where|for|used)\b", d, re.I):
        return "dir"
    return "file"


def _config_role(path, desc):
    p = path.lower()
    d = (desc or "").lower()
    base = p.rstrip("/").rsplit("/", 1)[-1]
    if p.startswith(("/dev/", "/proc/", "/sys/", "/run", "/tmp")) or "/var/run" in p or "/var/tmp" in p:
        return "runtime"
    if "/cache" in p or "cache" in base or re.search(r"\bcached?\b", d):
        return "cache"
    if "/var/lib" in p or "/var/log" in p or "/var/spool" in p or re.search(
            r"\b(spool|log file|log directory|state file|persistent state)\b", d):
        return "state"
    if "/usr/share" in p or "/usr/local/share" in p or "/share/" in p:
        return "data"
    if re.search(r"\b(runtime|socket|pid file|temporary)\b", d):
        return "runtime"
    if re.match(r"^/(usr/)?(local/)?s?bin/", p):
        return "other"          # an executable listed in FILES, not a configuration file
    return "config"


def _config_format(path):
    base = re.sub(r"\([^)]*\|[^)]*\)", "", path).rstrip("/").rsplit("/", 1)[-1].lower()
    if base == "config" and path.rstrip("/").lower().endswith("/.ssh/config"):
        return "ssh_config"
    if base in CFG_BASE_FORMAT:
        return CFG_BASE_FORMAT[base]
    m = re.search(r"\.([a-z0-9]{1,6})$", base)
    if m:
        return CFG_EXT_FORMAT.get(m.group(1))
    return None


def _config_access(desc):
    d = (desc or "").lower()
    if re.search(r"\b(written|writes|is created|created by|is updated|updated by|is modified|modified by|"
                 r"appended|stores?\b|written by|recorded in)\b", d):
        return "write"
    return "read"


def _blank_prov(note, kind="pending"):
    return prov(kind, [], confidence="low", review="pending" if kind == "pending" else "auto-accepted", note=note)


def _env_item(name, desc, src_span, evidence, method, bucket):
    kind = _env_kind(desc)
    default = _env_default(desc)
    values = _env_values(kind, desc)
    required = True if desc and re.search(r"\bmust be (?:set|defined)\b|\bis required\b", desc, re.I) else None
    score = {"high": 0.9, "medium": 0.6, "low": 0.3}[bucket]
    p = prov(method, [src_span], confidence=bucket,
             note=f"env var from {evidence}: name {('parsed from the block tag' if 'environment' in evidence and evidence.startswith('man') else 'parsed deterministically')}; "
                  f"kind/default/values inferred from the description words")
    attach_confidence(p, conf_detail(score, bucket, [evidence], "rule-v1"))
    fp = {"name": prov("parsed" if evidence.startswith("man") else "extracted", [src_span], confidence=bucket),
          "kind": prov("inferred", [src_span], confidence="low" if desc else "low",
                       note=f"kind-map env-v1: {kind} from description words"),
          "default": prov("inferred", [src_span], confidence="low", note="default value parsed from the description"),
          "description": (prov("extracted", [src_span], confidence=bucket) if desc else
                          _blank_prov("no descriptive text in the document block; model residue (not run)"))}
    item = {"name": name, "description": desc, "kind": kind, "default": default, "values": values,
            "required": required, "related_option": None, "evidence": evidence,
            "provenance": p, "confidence": bucket, "confidence_detail": p["confidence_detail"],
            "field_provenance": fp}
    return item


def _config_item(path, desc, src_span, evidence, method, bucket):
    kind = _config_kind(path, desc)
    role = _config_role(path, desc)
    fmt = _config_format(path)
    access = _config_access(desc)
    score = {"high": 0.9, "medium": 0.6, "low": 0.3}[bucket]
    p = prov(method, [src_span], confidence=bucket,
             note=f"config path from {evidence}: path parsed from the block tag; kind/role/format/access by "
                  f"path+rules (cfg-role-v1, cfg-format-v1)")
    attach_confidence(p, conf_detail(score, bucket, [evidence], "rule-v1"))
    fp = {"path": prov("parsed" if evidence.startswith("man") else "extracted", [src_span], confidence=bucket),
          "description": (prov("extracted", [src_span], confidence=bucket) if desc else
                          _blank_prov("no descriptive text in the document block; model residue (not run)")),
          "kind": prov("inferred", [src_span], confidence="low", note="cfg-role-v1: file|dir|glob from the path shape/description"),
          "role": prov("inferred", [src_span], confidence="low", note="cfg-role-v1: role from path words"),
          "format": prov("inferred", [src_span], confidence="low", note="cfg-format-v1: format from extension/basename"),
          "access": prov("inferred", [src_span], confidence="low", note="cfg-role-v1: access from description verbs")}
    return {"path": path, "kind": kind, "role": role, "format": fmt, "description": desc, "access": access,
            "evidence": evidence, "provenance": p, "confidence": bucket,
            "confidence_detail": p["confidence_detail"], "field_provenance": fp}


def _clean_roff_line(line: str) -> str:
    s = line
    if s.startswith('.\\"') or s.startswith(".\\#"):
        return ""
    s = re.sub(r"^\.\s*[A-Za-z0-9]+\s*", "", s)
    s = re.sub(r"\.\s*Ev\s+", "", s)
    s = roff.unescape(s)
    s = re.sub(r"\s+", " ", s).strip()
    return s


def _inline_env_items(man_text, help_text, man_rel, man_sha, help_rel, help_sha):
    """(c) inline env mentions: `$VAR` in man/help text, `.Ev VAR` macros in man prose, `VAR =` in help."""
    out = []
    code_like = re.compile(r"^\s*(?:if|for|while|case|then|fi|do|done|elif|else)\b|"
                           r"\$[({\`]|[;&]\s*(?:then|fi|do)\b|\bexport\b\s*$")
    env_signal = re.compile(r"\b(environment|environ|env|variable|variables|var|set to|sets|default|overrides?|"
                            r"specif\w*|configur\w*|defin\w*|unset|exported|honou?rs?)\b", re.I)
    if man_text and man_rel:
        for i, raw in enumerate(man_text.splitlines(), 1):
            if raw.startswith('.\\"') or raw.startswith(".\\#"):
                continue
            macro_hits = set(re.findall(r"\.\s*Ev\s+([A-Z][A-Z0-9_]{1,})", raw))
            dollar_hits = set(re.findall(r"\$([A-Z][A-Z0-9_]{1,})", raw))
            line = _clean_roff_line(raw)
            if not env_signal.search(line):
                dollar_hits = set()     # a bare $VAR is kept only in a sentence that talks about the environment
            hits = macro_hits | dollar_hits
            if not hits:
                continue
            if len(line.split()) < 5 or code_like.search(line):
                continue    # a usage/example line is not a description sentence
            for nm in sorted(hits):
                if nm in ENV_STOP or nm in ("TRUE", "FALSE") or nm.isdigit():
                    continue
                out.append((nm, line[:ENV_DESC_MAX], "inline-man", src("man", man_rel, man_sha, i, i)))
    if help_text and help_rel:
        for i, raw in enumerate(help_text.splitlines(), 1):
            line = norm_ws(raw)
            hits = set(re.findall(r"\$([A-Z][A-Z0-9_]{1,})", raw)) if env_signal.search(line) else set()
            # `NAME=value` alone, or `NAME=value` then 2+ spaces and a description: an env-var line,
            # not prose that happens to contain `A = B` (e.g. date's `FMT='date' for date only ...`)
            m = re.match(r"^\s*([A-Z][A-Z0-9_]{2,})=(\S*)\s*$", raw) or \
                re.match(r"^\s*([A-Z][A-Z0-9_]{2,})=(\S+)\s{2,}(\S.*)$", raw)
            if m and not (m.group(2).isupper() and len(m.group(2)) > 2):
                hits.add(m.group(1))
            if not hits:
                continue
            if len(line.split()) < 5 or code_like.search(line):
                continue
            for nm in sorted(hits):
                if nm in ENV_STOP or nm.isdigit():
                    continue
                out.append((nm, line[:ENV_DESC_MAX], "inline-help", src("help", help_rel, help_sha, i, i)))
    return out


def _help_env_block(help_text, help_rel, help_sha):
    """(d) a help-capture ENVIRONMENT block: `NAME  description` lines or NAME + indented prose."""
    out = []
    if not help_text or not help_rel:
        return out
    lines = help_text.splitlines()
    for i, l in enumerate(lines):
        if not re.match(r"^\s*ENVIRONMENT(?:\s+VARIABLES)?\s*:?\s*$", l, re.I):
            continue
        j = i + 1
        cur = None
        while j < len(lines) and j < i + 60:
            raw = lines[j]
            if not raw.strip():
                cur = None
                j += 1
                if j < len(lines) and lines[j].strip() and not lines[j][:1].isspace():
                    if not re.match(r"^([A-Z][A-Z0-9_]{2,})(?:\s{2,}.+)?$", lines[j]):
                        break
                continue
            if not raw[:1].isspace():
                m = re.match(r"^([A-Z][A-Z0-9_]{2,})(?:\s{2,}(.+))?$", raw)
                if not m:
                    break
                nm = m.group(1)
                if nm in ENV_STOP:
                    j += 1
                    continue
                cur = {"name": nm, "desc": (m.group(2) or "").strip(), "line": j + 1}
                out.append(cur)
                j += 1
                continue
            if cur is not None:
                cur["desc"] = (cur["desc"] + " " + raw.strip()).strip()
            j += 1
        break
    items = []
    for o in out:
        d = norm_ws(o["desc"])[:ENV_DESC_MAX]
        items.append((o["name"], d if len(d) >= 8 else None, o["line"]))
    return items


def _distinct_sources(items, key_prov="provenance", cap: int = 12):
    out, seen = [], set()
    for it in items:
        for s in (it.get(key_prov) or {}).get("sources", []):
            k = (s.get("file"), s.get("sha256"), tuple(s.get("span") or []))
            if k in seen:
                continue
            seen.add(k)
            out.append(s)
    return out[:cap]


def build_operating_surface(card: dict, ctx: dict, name: str):
    """Build the config_files and env_vars field envelopes (protocol 23 §2.14/§2.15, 2-R41)."""
    pg = ctx.get("pg")
    man_rel, man_sha = ctx.get("man_rel"), ctx.get("man_sha")
    help_text, help_rel, help_sha = ctx.get("help_text") or "", ctx.get("help_rel"), ctx.get("help_sha")
    man_text = ctx.get("man_text") or ""
    meta_src = [src("dataset-meta", ctx["meta_rel"], ctx["meta_sha"], 1, ctx["meta_lines"])]

    env_items: list[dict] = []
    env_idx: dict[str, int] = {}
    cfg_items: list[dict] = []
    cfg_idx: dict[str, int] = {}

    def add_env(item: dict):
        nm = item["name"]
        if nm in env_idx:
            i = env_idx[nm]
            if env_items[i]["evidence"].startswith("inline") and not item["evidence"].startswith("inline"):
                env_items[i] = item     # a structured source replaces an inline mention
            return
        env_idx[nm] = len(env_items)
        env_items.append(item)

    def add_cfg(item: dict):
        p = item["path"]
        if p in cfg_idx:
            return
        cfg_idx[p] = len(cfg_items)
        cfg_items.append(item)

    # ---- (a) man ENVIRONMENT section blocks
    if pg is not None and man_rel:
        env_secs, file_secs = _ops_sections(pg)
        for _sec, (a, b) in env_secs:
            for blk in _section_blocks(pg, a, b):
                names = _env_names_from_tag(blk.get("tag_text") or _tag_of(pg, blk))
                if not names:
                    continue
                desc = _block_desc(pg, blk)
                sp = src("man", man_rel, man_sha, blk["tag_start"], max(blk["tag_end"], blk["body_end"]))
                for nm in names:
                    add_env(_env_item(nm, desc, sp, "man-environment", "parsed", "high"))
        # ---- (b) man FILES section blocks
        for _sec, (a, b) in file_secs:
            for blk in _section_blocks(pg, a, b):
                paths = _config_paths_from_tag(blk.get("tag_text") or _tag_of(pg, blk))
                if not paths:
                    continue
                desc = _block_desc(pg, blk, max_chars=CFG_DESC_MAX)
                sp = src("man", man_rel, man_sha, blk["tag_start"], max(blk["tag_end"], blk["body_end"]))
                for p in paths:
                    add_cfg(_config_item(p, desc, sp, "man-files", "parsed", "high"))

    # ---- (c) inline env mentions in man / help text (low confidence)
    for nm, desc, evidence, sp in _inline_env_items(man_text, help_text, man_rel, man_sha, help_rel, help_sha):
        add_env(_env_item(nm, desc, sp, evidence, "inferred", "low"))

    # ---- (d) help-capture ENVIRONMENT block (medium confidence; replaces an inline mention)
    for nm, desc, line in _help_env_block(help_text, help_rel, help_sha):
        add_env(_env_item(nm, desc, src("help", help_rel, help_sha, line, line),
                          "help-environment", "extracted", "medium"))

    # ---- related_option: an env var whose description names an option form (e.g. TMPDIR ↔ -T)
    forms = []
    for o in card.get("options", {}).get("value", []):
        for f in o.get("forms", []):
            tok = f["form"].split("=")[0]
            if len(tok) >= 2:
                forms.append((tok, o["label"]))
    if forms:
        for it in env_items:
            d = it.get("description") or ""
            if not d:
                continue
            for tok, lab in forms:
                if re.search(r"(?<![\w-])%s(?![\w-])" % re.escape(tok), d):
                    it["related_option"] = lab
                    break

    def envelope(items, field, method_any, note):
        if not items:
            p = _blank_prov(f"{note}: none documented in the snapshot")
            return {"value": [], "provenance": p}
        srcs = _distinct_sources(items) or meta_src
        buckets = [it["confidence"] for it in items]
        bucket = "high" if "high" in buckets else ("medium" if "medium" in buckets else "low")
        score = {"high": 0.9, "medium": 0.6, "low": 0.3}[bucket]
        p = prov(method_any, srcs, confidence=bucket,
                 note=f"{note}; {len(items)} items; evidence "
                      + ",".join(sorted({it["evidence"] for it in items})))
        attach_confidence(p, conf_detail(score, bucket, sorted({it["evidence"] for it in items}), "rule-v1"))
        return {"value": items, "provenance": p}

    cfg_env = envelope(cfg_items, "config_files", "parsed",
                       "config paths from the man FILES section (protocol 23 §2.14)")
    env_env = envelope(env_items, "env_vars",
                       "parsed" if any(it["evidence"].startswith("man") for it in env_items) else "extracted",
                       "environment variables from man ENVIRONMENT, inline mentions and help (protocol 23 §2.15)")
    return cfg_env, env_env


# --------------------------------------------------------------------------- consensus annotation
def consensus_for(option: dict, name: str, family: str, index: dict, opt_class: str) -> dict:
    """2-R29 §8.1 same-class support annotation (never an adoption rule)."""
    longs = [f["form"].split("=")[0] for f in option["forms"] if f["form"].startswith("--")]
    feat = option.get("features") or {}
    doc_ok = bool(feat.get("in_man") or feat.get("in_help"))
    fams_docs = [f for f, v in (index["docs"].get(name) or {}).items() if v]
    fams_present = index["present"].get(name) or []
    n_all = len(fams_docs)
    if not longs or not doc_ok or n_all == 0:
        return {"level": "none", "k": 0, "n": n_all, "k_same": 0, "n_same": 0, "k_other": 0, "n_other": 0,
                "support_same_class": None, "support_other_class": None,
                "classes_known": False, "basis": "no documented long form or no documented families"}
    classes = index["classes"].get(name) or {}
    same = [f for f in fams_docs if classes.get(f) == opt_class and opt_class != "unknown"]
    other = [f for f in fams_docs if f not in same]
    k = 0
    for lf in longs:
        holders = set(index["longs"].get(name, {}).get(lf, []))
        k = max(k, len(holders & set(fams_docs)))
    k_same = 0
    for lf in longs:
        holders = set(index["longs"].get(name, {}).get(lf, []))
        k_same = max(k_same, len(holders & set(same)))
    k_other = max(0, k - k_same)
    n_same, n_other = len(same), len(other)
    sup_same = round(k_same / n_same, 3) if n_same else None
    sup_other = round(k_other / n_other, 3) if n_other else None
    if k >= 2 and n_all and k / n_all < 0.5:
        level = "contested"
    elif n_same == 0:
        level = "none"
    elif k_same >= 3 and n_same >= 3 and k_same / n_same >= 0.9:
        level = "high"
    elif (k_same >= 2 and n_same and k_same / n_same >= 0.75) or (k >= 5 and k == n_all):
        level = "medium"
    else:
        level = "low"
    return {"level": level, "k": k, "n": n_all, "k_same": k_same, "n_same": n_same,
            "k_other": k_other, "n_other": n_other, "support_same_class": sup_same,
            "support_other_class": sup_other,
            "classes_known": any(c != "unknown" for c in classes.values()),
            "basis": "docs source (man+help) long options over the 9 snapshots; same-class = equal implementation class"}


# --------------------------------------------------------------------------- undocumented candidates
_UNDOC = None


def undoc_candidates(snapshot: str, name: str, index: dict):
    global _UNDOC
    if not snapshot.startswith("macos"):
        return None
    if _UNDOC is None:
        _UNDOC = {"sha": sha_of(UNDOC_TSV), "rows": {}}
        if os.path.isfile(UNDOC_TSV):
            for i, line in enumerate(open(UNDOC_TSV, errors="replace"), 1):
                parts = line.rstrip("\n").split("\t")
                if len(parts) == 2 and parts[1].startswith("--"):
                    _UNDOC["rows"].setdefault(parts[0], []).append((parts[1], i))
    rows = _UNDOC["rows"].get(name) or []
    if not rows:
        return []
    fam_docs = set((index["docs"].get(name) or {}).keys())
    out = []
    for tok, line in rows[:60]:
        in_family = tok in {f for f, v in (index["docs"].get(name) or {}).items() if v}
        holders = set(index["longs"].get(name, {}).get(tok, []))
        out.append({
            "token": tok, "program": name, "confidence": "low", "method": "inferred",
            "note": "strings -a probe token present in the shipped binary and absent from this program's docs "
                    "(2-R28); never a card option (D167)",
            "in_other_family_docs": bool(holders - fam_docs),
            "families_documenting": sorted(holders),
            "provenance": prov("inferred",
                               [src("derived", "docs/2-research/data/program-surface/CENSUS-strings-macos-candidates.tsv",
                                    _UNDOC["sha"], line, line, quote=f"{name}\t{tok}")],
                               confidence="low",
                               note="CENSUS-strings-macos (2-R28): strings probe cross-check, low confidence"),
        })
    return out


def fix_source_paths(obj, name: str):
    """Rewrite provenance source file paths to be relative to the snapshot directory."""
    prefix = f"programs/{name}/"

    def walk(o):
        if isinstance(o, dict):
            f = o.get("file")
            if isinstance(f, str) and "sha256" in o and "span" in o:
                if not f.startswith(("programs/", "os/", "docs/", "data/")):
                    o["file"] = prefix + f.lstrip("./")
            for v in o.values():
                walk(v)
        elif isinstance(o, list):
            for v in o:
                walk(v)

    walk(obj)
    return obj


def stamp_schema_version(obj, version=SCHEMA_VERSION):
    """Stamp schema_version = current on every provenance record in a card (the card was built by
    this protocol version; the base card from cardbuild.py carries the protocol v1.0 string)."""
    if isinstance(obj, dict):
        if "method" in obj and "sources" in obj and "confidence" in obj and "review" in obj:
            obj["schema_version"] = version
        for v in obj.values():
            stamp_schema_version(v, version)
    elif isinstance(obj, list):
        for v in obj:
            stamp_schema_version(v, version)


# --------------------------------------------------------------------------- gates (stage 5)
def check_prov(p: dict, value=None, allow_pending=True):
    """G7: method, sources (sha256+span) for non-pending, schema_version, confidence, review."""
    if not isinstance(p, dict):
        return False, "provenance missing"
    if p.get("method") not in METHODS:
        return False, "method invalid"
    if p.get("schema_version") != SCHEMA_VERSION:
        return False, "schema_version"
    if p.get("confidence") not in CONF_BUCKETS:
        return False, "confidence"
    rv = p.get("review") or {}
    if rv.get("status") not in REVIEW:
        return False, "review"
    if p["method"] == "pending":
        return (True, "") if allow_pending else (False, "pending not allowed")
    srcs = p.get("sources") or []
    if not srcs:
        return False, "no sources"
    for s in srcs:
        if not s.get("file") or not re.match(r"^[a-f0-9]{64}$", s.get("sha256") or ""):
            return False, "source file/sha"
        sp = s.get("span")
        if not (isinstance(sp, list) and len(sp) == 2 and all(isinstance(x, int) and x >= 0 for x in sp)):
            return False, "source span"
    return True, ""


def compute_gates(card: dict, ctx: dict, name: str):
    doc_blob = ctx.get("doc_blob") or ""
    options = card["options"]["value"]
    pos = card["positionals"]["value"]
    g = {}
    # G1: every emitted option form and positional name occurs in the decoded full document text
    bad = []
    for o in options:
        for f in o["forms"]:
            tok = f["form"].split("=")[0]
            if tok not in doc_blob:
                bad.append(tok)
    for p in pos:
        if p["name"] not in doc_blob and p["name"].lower() not in doc_blob.lower():
            bad.append(p["name"])
    g["G1_forms_in_doc"] = not bad
    g["G1_rejected_candidates"] = ctx.get("stats", {}).get("n_gate_dropped", 0)
    g["G2_dash"] = all(f["form"].startswith("-") for o in options for f in o["forms"])
    labs = [o["label"] for o in options]
    g["G3_labels"] = all(re.match(r"^[a-z0-9]+(-[a-z0-9]+)*$", l) for l in labs) and len(labs) == len(set(labs))
    g["G4_kinds"] = all((o.get("value") or {}).get("kind", "text") in VALUE_KINDS for o in options) and \
        all(e["kind"] in EFFECT_KINDS for e in card["outcome"]["value"]["effects"])
    g["G5_subcommands"] = True  # no subcommand names are emitted by the deterministic builder
    g["G6_required_fields"] = all(k in card for k in REQUIRED_FIELDS) and card.get("schema_version") == SCHEMA_VERSION
    ok7 = True
    reasons = []
    for f in GATE_FIELDS:
        if f not in card or not isinstance(card[f], dict):
            continue
        ok, why = check_prov(card[f]["provenance"], card[f]["value"])
        if not ok:
            ok7 = False
            reasons.append(f"{f}:{why}")
        if f in ("options", "positionals", "inputs", "outputs", "references"):
            for it in card[f]["value"]:
                ok, why = check_prov(it["provenance"])
                if not ok:
                    ok7 = False
                    reasons.append(f"{f}.item:{why}")
    g["G7_provenance"] = ok7
    g["G7_reasons"] = reasons[:5]
    dv = card["description"]["value"]
    sents = dv.get("sentences") or []
    join_ok = dv.get("text") == " ".join(s.get("text", "") for s in sents)
    pending = card["description"]["provenance"].get("method") == "pending"
    span_ok = pending or all(s.get("span_exact") and s.get("sources") for s in sents)
    words = len((dv.get("text") or "").split())
    g["G8_span_contract"] = bool(join_ok and span_ok)
    g["G8_description"] = bool(400 <= words <= 1000 and join_ok and span_ok)
    g["G8_words"] = words
    return g


# --------------------------------------------------------------------------- field records (stage 6)
def make_field_record(field, snapshot, family_key, name, envelope, program_rid, deps_extra=None, versions_extra=None):
    value, p = envelope["value"], envelope["provenance"]
    deps = [{"record": "program", "record_id": program_rid}] if program_rid else []
    seen = set()
    for s in p.get("sources", []):
        k = (s.get("file"), s.get("sha256"))
        if k in seen or not k[0]:
            continue
        seen.add(k)
        deps.append({"record": f"sources:{k[0]}", "sha256": k[1]})
    for d in deps_extra or []:
        if d not in deps:
            deps.append(d)
    versions = {"parser": PARSERS.get(field, "v1")}
    if versions_extra:
        versions.update(versions_extra)
    rid = record_id(field, deps, versions, value, p.get("sources", []))
    rec = {"field": field, "program": name, "family": snapshot, "schema_version": SCHEMA_VERSION,
           "record_id": rid, "depends_on": deps, "versions": versions,
           "value": value, "provenance": p}
    return rec


def provenance_line(field, snapshot, name, envelope, rid, versions, outcome="accepted", reason=None,
                    item=None, gate=None):
    p = envelope["provenance"] if envelope else {"method": "pending", "sources": []}
    line = {"at": DATE, "program": name, "family": snapshot, "field": field, "record_id": rid,
            "method": p.get("method"), "parser": versions.get("parser") if versions else None,
            "mapping": {k: v for k, v in (versions or {}).items() if k != "parser"} or None,
            "model": p.get("model"), "prompt_id": p.get("prompt_id"),
            "sources": [{"file": s.get("file"), "sha256": s.get("sha256"), "span": s.get("span")}
                        for s in p.get("sources", [])[:12]],
            "outcome": outcome}
    if item:
        line["item"] = item
    if gate:
        line["gate"] = gate
    if reason:
        line["reason"] = reason
    return line
