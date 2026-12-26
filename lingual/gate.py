#!/usr/bin/env python3
"""lingual/gate.py — the lingual gate G-L1…G-L7 (protocol 26 §5), rule versions ling-gate-v1 / v1.1.

One function gates one asset:

    gate_record(rec, floors=None, peers=None, variant="ling-gate-v1")

`rec` is a protocol 26 §2 asset record (or a partial one with at least kind, text,
anchor.quote, fields).  The result is the `gate` block of §2:

    {"rule_version", "pass", "status", "failures": ["G-L2 …", …], "rules": {G-L1..G-L7}}

where every rule carries its own pass flag and detail, `status` ∈ pass | below_floor | rejected
(below_floor = the only failure is the soft G-L1 floor clause), and `metrics` / `aspects` are the
§2 blocks.

Reused code (not re-implemented):
  * sentence support — `eval/desc_lib.py`: `token_sets`, `sentence_support`, `content_tokens`
    (the 2-R30 §8.2 scorer; the same one 2-R42/2-R44 measured 0.844/0.609 with);
  * aspect regexes — `probes/lingual/audit.py`: ACTION_VERBS, VALUE_KIND, DEFAULT, INTERACTION,
    LITERAL, ENV_EFFECT, ENV_TYPE, PRECEDENCE, CONFIG_FORMAT, CONFIG_WHAT_READ, starts_with_verb
    (the 2-R43 audit);
  * the strict sentence loop of the 2-R44 pilot gate (`probes/lingual/vendor.py: gate`):
    sentences with support < 0.6 are dropped before the mean.

Rule versions
  ling-gate-v1    protocol 26 §5 as written: G-L2 strict content-token support, mean ≥ 0.80 over
                  sentences ≥ 0.6; G-L4 action_verb = first token is a verb (audit.starts_with_verb).
  ling-gate-v1.1  the 2-R44 §4 finding applied as a rule version: the support scorer is the
                  stemmed (loose) variant where the anchor is shorter than 200 words (the strict
                  metric was calibrated on 400-word documents, not on 1–3-line anchor spans), and
                  action_verb accepts one leading adverb ("Recursively copies").  Thresholds
                  (0.80, drop 0.6) are unchanged.
  ling-gate-v1.2  short-span kinds (2-R69):
                  (a) G-L2 short-anchor leniency: where the anchor is shorter than 200 words a
                      sentence's support is min(1.0, matched / (n_content − 1)) for sentences of
                      ≥ 3 content tokens — one unanchored content token is forgiven in a short
                      condensation of a span anchor (the 0.80 floor and the 0.6 drop stay;
                      sentences of 1–2 content tokens are scored as before);
                  (b) G-L6 literal guard: "default is not stated" / "n/a" / an article or a
                      non-scalar field value ('[ ]', '{ }', a Kconfig block) is not a stated
                      default;  role/access check skipped when the declared role has no
                      vocabulary row ("runtime");
                  (c) P4 sentinels: a declared field equal to the n/a sentinel carries no value
                      and does not make a default/precedence/format aspect required; env_var's
                      `default_stated` is required only where the anchor or the record carries a
                      default (the P4 rule config_path already had).
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for _p in (os.path.join(REPO, "eval"), os.path.join(REPO, "probes", "lingual")):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import desc_lib as DL  # noqa: E402  (2-R30 support scorer)
import audit as AU  # noqa: E402      (2-R43 aspect regexes)

GATE_VERSION = "ling-gate-v1"
GATE_VERSIONS = ("ling-gate-v1", "ling-gate-v1.1", "ling-gate-v1.2")
FLOORS_PATH = os.path.join(REPO, "lingual", "floors.json")

SHORT_ANCHOR_WORDS = 200      # v1.1: below this the anchor is a span, not a document
LENIENCY_WORDS = 200          # v1.2: below this one unanchored content token per sentence is forgiven
LENIENCY_MIN_TOKENS = 3       # v1.2: only sentences with this many content tokens get the leniency
SENTINELS = ("n/a", "na", "none", "unknown", "unset", "unspecified", "null")
DUP_JACCARD = 0.85            # G-L5 near-duplicate threshold (token 4-gram shingles)


def has_value(v) -> bool:
    """A declared field carries a value (the n/a sentinel and the empty forms carry none, P4)."""
    if v is None or v == "" or v == []:
        return False
    if isinstance(v, str) and v.strip().lower() in SENTINELS:
        return False
    return True


def simple_literal(v) -> str | None:
    """A field value usable as a literal comparison in G-L6 (a scalar, not a nested block)."""
    if not has_value(v):
        return None
    s = str(v).strip()
    if "\n" in s or len(s) > 40 or len(s.split()) > 4:
        return None
    if re.search(r"[{}\[\]]|kconfig|^config |^\s*tristate", s):
        return None
    return s.strip("'\"")


NEGATION_VALUE_WORDS = {"not", "no", "none", "n/a", "na", "nothing", "unset", "unknown", "empty",
                        "unspecified", "undefined", "absent", "missing", "a", "an", "the"}

# v1.2 G-L2 evidence vocabulary: the declared fields the prompt is given (protocol 26 §4) are record
# evidence for the support score of a span-anchored asset, alongside the anchor block.
EVIDENCE_FIELDS = ("kind", "type", "knob_kind", "values", "format", "role", "access", "default",
                   "layer", "volatility", "evidence_tier")
# v1.2 G-L4 env effect: the verb stems of audit.ENV_EFFECT (the models write "controlling …
# support", "setting …", which the inflected audit regex misses).
ENV_EFFECT_STEM = re.compile(
    r"\b(controlling|controls?|controlled|specif(?:y|ies|ied|ying)|determin(?:e|es|ed|ing)|"
    r"indicat(?:e|es|ed|ing)|select(?:s|ed|ing)?|chang(?:e|es|ed|ing)|tell(?:s|ing)?|hold(?:s|ing)?|"
    r"contain(?:s|ed|ing)?|provid(?:e|es|ed|ing)|affect(?:s|ed|ing)?|govern(?:s|ed|ing)?|"
    r"driv(?:e|es|en|ing)|enabl(?:e|es|ed|ing)|disabl(?:e|es|ed|ing)|setting)\b", re.I)


def field_vocab(fields: dict) -> str:
    """The declared field values as support vocabulary (n/a sentinels skipped)."""
    out = []
    for k in EVIDENCE_FIELDS:
        v = (fields or {}).get(k)
        if not has_value(v):
            continue
        if isinstance(v, (list, tuple)):
            out += [str(x) for x in v if has_value(x)]
        else:
            out.append(str(v))
    return " ".join(out)

# The outcome text the card builder (protocol 23) emitted on 96.5 % of cards (2-R43 audit).
TEMPLATES = (
    "Runs and writes its primary output to standard output. No exit-status section is documented; "
    "exit behaviour is not asserted.",
    "No exit-status section is documented; exit behaviour is not asserted.",
    "Runs and writes its primary output to standard output.",
)

KIND_ALIASES = {"option.value_description": "option.value_description"}


# --------------------------------------------------------------------------- floors
def load_floors(path: str | None = None) -> dict:
    with open(path or FLOORS_PATH) as f:
        return json.load(f)


def floor_for(floors: dict, kind: str, available_words: int | None = None) -> dict:
    """Band for a kind; card.description is conditional on available_words (protocol 26 §3.1)."""
    k = (floors.get("kinds") or {}).get(kind)
    if not k:
        raise KeyError(f"unknown kind {kind!r} (no floors row)")
    band = {"kind": kind, "min": k["min"], "max": k["max"], "target": k.get("target"),
            "available_words": available_words, "below_floor": False, "short_of_target": False,
            "above_cap": False}
    if kind == "card.description":
        # min 40 always; 400 only where the document has >= 400 available words
        band["min_base"] = k["min"]
        if available_words is not None and available_words >= 400:
            band["min"] = 400
        else:
            band["short_of_target"] = True
            band["min"] = k["min"]
    return band


# --------------------------------------------------------------------------- text utilities
def words(text: str | None) -> int:
    return len((text or "").split())


def split_sentences(text: str | None) -> list[str]:
    t = re.sub(r"\s+", " ", (text or "")).strip()
    if not t:
        return []
    return [s.strip() for s in re.split(r"(?<=[.!?])\s+", t) if s.strip()]


def normalize(text: str | None) -> str:
    t = (text or "").lower()
    t = re.sub(r"[^a-z0-9\s]+", " ", t)
    return re.sub(r"\s+", " ", t).strip()


def text_hash(text: str | None) -> str:
    return hashlib.sha256((text or "").encode("utf-8")).hexdigest()


def dup_hash(text: str | None) -> str:
    """G-L5 hash of the normalised text (the record's own duplicate key)."""
    return hashlib.sha256(normalize(text).encode("utf-8")).hexdigest()


def shingles(text: str | None, n: int = 4) -> set:
    toks = normalize(text).split()
    if len(toks) < n:
        return {" ".join(toks)} if toks else set()
    return {" ".join(toks[i:i + n]) for i in range(len(toks) - n + 1)}


class DuplicateIndex:
    """G-L5 near-duplicate index: normalised-text hash + 4-gram shingle Jaccard."""

    def __init__(self, jaccard: float = DUP_JACCARD):
        self.jaccard = jaccard
        self.rows = []            # (record_id, dup_hash, shingle set)
        self.by_hash = {}

    def add(self, record_id: str, text: str | None) -> None:
        h = dup_hash(text)
        sh = shingles(text)
        self.rows.append((record_id, h, sh))
        self.by_hash.setdefault(h, []).append(record_id)

    def near(self, text: str | None, exclude: str | None = None) -> list[dict]:
        if not normalize(text):
            return []                       # an empty text is not a duplicate, it is a missing text
        h = dup_hash(text)
        sh = shingles(text)
        out = []
        for rid, h2, sh2 in self.rows:
            if rid == exclude:
                continue
            if h2 == h:
                out.append({"record_id": rid, "jaccard": 1.0, "identical": True})
                continue
            if not sh or not sh2:
                continue
            # cheap size guard before the set intersection
            if min(len(sh), len(sh2)) / max(len(sh), len(sh2)) < self.jaccard:
                continue
            j = len(sh & sh2) / len(sh | sh2)
            if j >= self.jaccard:
                out.append({"record_id": rid, "jaccard": round(j, 3), "identical": False})
        out.sort(key=lambda x: -x["jaccard"])
        return out


# --------------------------------------------------------------------------- literals
def literals_in(text: str | None) -> list[str]:
    """audit.LITERAL matches (option forms, paths, upper-case tokens, numbers, quoted strings).

    A quoted literal ('..', "as is") is reduced to its content: the quotes are punctuation, the
    literal is what the document says."""
    return [x[0] for x in literal_classes(text)]


TERM_CLASSES = ("option", "path", "upper", "number")


def literal_classes(text: str | None) -> list[tuple[str, str]]:
    """(literal, class) pairs; class ∈ option | path | upper | number | quote."""
    out = []
    for m in AU.LITERAL.finditer(text or ""):
        raw = m.group(0)
        lit = raw.rstrip(".,;:)")
        quoted = len(lit) >= 2 and lit[0] == lit[-1] and lit[0] in "'\""
        if quoted:
            lit = lit[1:-1].strip()
        if not lit:
            continue
        if quoted:
            cls = "quote"
        elif lit.startswith("-"):
            cls = "option"
        elif lit.startswith("/"):
            cls = "path"
        elif re.match(r"^[A-Z][A-Z0-9_]{2,}$", lit):
            cls = "upper"
        else:
            cls = "number"
        out.append((lit, cls))
    return out


def g3_is_term(lit: str, cls: str) -> bool:
    """G-L3 closed-world terms: option forms, paths, env names / upper-case tokens, numbers, and a
    quoted single-token value.  A multi-word quoted phrase is prose (G-L2 support covers it)."""
    if cls == "quote":
        return " " not in lit
    return cls in TERM_CLASSES


def allowed_forms(fields: dict, rec: dict) -> set:
    forms = {f.lower() for f in (fields.get("forms") or []) if isinstance(f, str)}
    lab = fields.get("label")
    if isinstance(lab, str):
        forms.add(lab.lower())
    for k in ("knob", "path", "name"):
        v = fields.get(k)
        if isinstance(v, str) and v:
            forms.add(v.lower())
    subj = rec.get("subject") or {}
    if isinstance(subj.get("id"), str):
        forms.add(subj["id"].lower())
    extra = fields.get("literals_allowed") or []
    forms |= {str(x).lower() for x in extra}
    return forms


# --------------------------------------------------------------------------- G-L2 support
def score_support(text: str | None, anchor_text: str | None, mode: str = "strict",
                  drop_below: float = 0.6, leniency: bool = False) -> dict:
    """Sentence support of `text` against `anchor_text` (2-R30/2-R44 scorer via desc_lib).

    mode "strict" = lowercased content tokens (>= 4 chars, minus stopwords) present in the anchor;
    mode "loose"  = stemmed forms accepted as well (desc_lib.sentence_support loose).
    leniency (v1.2) = for a sentence with >= LENIENCY_MIN_TOKENS content tokens one unanchored
    content token is forgiven: score = min(1.0, matched / (n_content - 1)); the raw score is kept
    in `score_raw`.  Sentences whose score is below `drop_below` are dropped before the mean."""
    doc_tok, doc_stem = DL.token_sets(anchor_text or "")
    rows = []
    for s in split_sentences(text):
        r = DL.sentence_support(s, doc_tok, doc_stem)
        if r is None:            # no content tokens: not scored (as in the 2-R44 pilot gate)
            rows.append({"sentence": s, "score": None, "score_raw": None, "n_content": 0})
            continue
        raw = r[mode]
        sc = raw
        if leniency and r["n"] >= LENIENCY_MIN_TOKENS:
            sc = min(1.0, (raw * r["n"]) / (r["n"] - 1))
        rows.append({"sentence": s, "score": round(sc, 3), "score_raw": round(raw, 3), "n_content": r["n"]})
    scored = [r for r in rows if r["score"] is not None]
    kept = [r for r in scored if r["score"] >= drop_below]
    dropped = [r for r in scored if r["score"] < drop_below]
    mean = round(sum(r["score"] for r in kept) / len(kept), 3) if kept else 0.0
    mean_all = round(sum(r["score"] for r in scored) / len(scored), 3) if scored else 0.0
    mean_raw = round(sum(r["score_raw"] for r in scored) / len(scored), 3) if scored else 0.0
    return {
        "mode": mode, "drop_below": drop_below, "leniency": bool(leniency),
        "n_sentences": len(rows), "n_scored": len(scored), "n_kept": len(kept),
        "mean": mean, "mean_all_sentences": mean_all, "mean_raw": mean_raw,
        "kept_text": " ".join(r["sentence"] for r in kept),
        "sentences_ge_08": round(sum(1 for r in scored if r["score"] >= 0.8) / max(1, len(scored)), 3),
        "dropped": dropped,
        "sentences": [{"sentence": r["sentence"], "score": r["score"], "score_raw": r["score_raw"],
                       "n_content": r["n_content"]} for r in rows],
    }


# --------------------------------------------------------------------------- G-L4 aspects
def verb_initial(text: str | None) -> bool:
    """2-R44 v1.1 action-verb test: a verb first, or one adverb ('Recursively copies') before it."""
    if AU.starts_with_verb(text or ""):
        return True
    toks = re.findall(r"[A-Za-z][A-Za-z-]*", text or "")[:4]
    for t in toks[1:]:
        if AU.starts_with_verb(t):
            return True
        if not t.lower().endswith("ly"):
            break
    return False


def _stem_verb(tok: str) -> bool:
    w = tok.lower()
    if AU.starts_with_verb(w) or w in SUP_VERBS:
        return True
    for suf in ("s", "es", "ed", "ing"):
        if w.endswith(suf) and w[:-len(suf)] in SUP_VERBS:
            return True
    return False


def has_verb(text: str | None, n: int = 15) -> bool:
    """A finite verb among the first n word tokens (man-page voice, for the purpose aspect)."""
    toks = re.findall(r"[A-Za-z][A-Za-z-]*", text or "")[:n]
    return any(_stem_verb(t) for t in toks)


PURPOSE = re.compile(
    r"\b(is|are|provides?|lists?|displays?|prints?|reads?|writes?|copys?|copies|creates?|manages?|"
    r"reports?|shows?|implements?|performs?|executes?|converts?|searches?|finds?|extracts?|builds?|"
    r"compiles?|edits?|processes?|handles?|controls?|configures?|sets?|gets?|sends?|receives?|"
    r"runs?|starts?|stops?|checks?|tests?|installs?|removes?|deletes?|renames?|copies?|moves?|"
    r"mounts?|unmounts?|queries?|sorts?|filters?|formats?|encodes?|decodes?|encrypts?|decrypts?|"
    r"generates?|computes?|calculates?|measures?|counts?|adds?|appends?|updates?|changes?|"
    r"returns?|outputs?|emits?|serves?|acts?|allows?|enables?|makes?)\b", re.I)

CAVEAT = re.compile(
    r"\b(default|defaults|by default|unless|initially|if not|when not|otherwise|cannot|can not|will not|"
    r"does not|only (?:with|if|when|when the|for)|requires?|must|note that|warning|fails?|error|"
    r"ignored|overrides?|takes precedence)\b", re.I)

# A restriction the text must state when the anchor states one (G-L4 option interaction).
INTERACTION_STRONG = re.compile(
    r"\b(equivalent to|same as|same effect as|implies|overrides?|ignored|incompatible|mutually exclusive|"
    r"cannot be used with|must not|takes precedence|supersedes|alias for|instead of)\b", re.I)

# Supplementary verbs for the card purpose test (man-page voice: "Rarp manipulates …", "Assists …").
SUP_VERBS = set("""
manipulate assist decompress compress compare modify operate contain include offer interact communicate
report display print write read copy list find search filter transform convert encode decode encrypt
decrypt extract run execute launch start stop manage configure control monitor inspect create delete
remove move rename mount unmount check verify test validate compile build install uninstall download
upload send receive serve query sort merge split join count measure calculate compute generate parse
format render emit return exit wait sleep watch trace debug log alter adjust apply attach bind browse
cache calculate capture change clean collect commit connect copy decode define delete deliver describe
detect determine discard distribute dump edit elaborate emit emulate enable enqueue ensure enumerate
escape evaluate examine execute expand export fetch fill flush force format generate handle hash hide
identify initialize insert inspect install intercept interpret issue iterate join keep launch limit link
load locate lock look maintain make manipulate map mark merge mount move name notify obtain open operate
optimize order output pack package parse patch perform permit pipe place populate print probe process
produce prompt protect provide publish pull push query queue read rebuild receive record redirect reduce
refresh reject reload remove rename render repair repeat replace report request require reset resolve
restart restore restrict resume retain retrieve return rewrite route run sample save scan schedule
search select send serve set share show shuffle shut signal skip sleep sort spawn split start stop store
stream strip submit supply suppress switch sync tag tell test throttle toggle touch trace track transform
translate transmit treat trigger truncate try turn uninstall unlock unset update upload use validate
verify view wait warn watch wrap write
""".split())


def anchor_states_default(anchor_text: str | None, strict: bool = False) -> bool:
    """The anchor states a default (audit.DEFAULT, plus the verb form 'defaults to').

    strict (v1.2, used to decide whether the default aspect is *required*): the anchor names a
    default value — 'default is X', 'defaults to X', 'default: X', 'default of X', 'if unset' —
    not merely the adjective ('default session type', 'default directory'), which made the aspect
    required on anchors that carry no default value."""
    a = anchor_text or ""
    if strict:
        return bool(DEFAULT_STATED_RE.search(a))
    return bool(AU.DEFAULT.search(a) or re.search(r"\bdefaults?\b", a, re.I))


DEFAULT_STATED_RE = re.compile(
    r"\bdefaults?\s+(?:value\s+)?(?:is|are|to|:|of|=)\b|\bdefaults?\s+to\b|"
    r"\bdefault\s+(?:value\s+)?(?:is|:|=)\b|\b(?:if|when)\s+(?:not\s+set|unset)\b|"
    r"\bunset by default\b|\bnot set\b[^.;]{0,30}\bdefault\b", re.I)

IO_VERB = re.compile(
    r"\b(read|reads|reading|input|inputs|stdin|accepts?|takes?|operand|operands|argument|arguments|"
    r"given|supplied|writ(?:e|es|ing|ten)|output|outputs|stdout|prints?|printing|displays?|"
    r"produc(?:e|es|ing)|emits?|generates?|returns?|reports?|creates?|writes?)\b", re.I)

CARD_OUTCOME_TEMPLATE = TEMPLATES[0]

ROLE_WORDS = {"config": ("configuration", "config", "settings"), "state": ("state",), "cache": ("cache",),
              "data": ("data",), "runtime": ("runtime",)}
ACCESS_WORDS = {"read": ("read", "reads", "read-only"), "write": ("write", "writes", "written")}
VOLATILITY_WORDS = ("static", "slow", "dynamic", "volatile")
LAYER_RE = re.compile(r"\bL[0-7]\b")


def _opt_value_kind(text: str) -> bool:
    return bool(AU.VALUE_KIND.search(text or ""))


def _type_word_class(text: str | None) -> str | None:
    """A crude type word stated in a sentence, for G-L6 agreement against fields.value_kind."""
    low = (text or "").lower()
    for cls, pats in (("number", (r"\bnumbers?\b", r"\bintegers?\b", r"\bdigits?\b", r"\bnumeric\b")),
                      ("boolean", (r"\bbooleans?\b", r"\btrue or false\b")),
                      ("path", (r"\bpaths?\b", r"\bdirectory\b", r"\bdir\b")),
                      ("file", (r"\bfiles?\b", r"\bfilenames?\b")),
                      ("enum", (r"\bone of\b", r"\benumerat", r"\bvalues? (?:are|is)\b")),
                      ("list", (r"\blists?\b", r"\bcomma-separated\b", r"\bcolon-separated\b")),
                      ("time", (r"\bseconds?\b", r"\bminutes?\b", r"\bdate\b", r"\btime\b")),
                      ("regexp", (r"\bpatterns?\b", r"\bregular expression\b", r"\bregexp?\b")),
                      ("port", (r"\bports?\b",)),
                      ("url", (r"\burls?\b",))):
        if any(re.search(p, low) for p in pats):
            return cls
    return None


KIND_CLASS = {"number": "number", "integer": "number", "string": "string", "text": "string",
              "path": "path", "file": "file", "dir": "path", "directory": "path", "enum": "enum",
              "list": "list", "time": "time", "regexp": "regexp", "port": "port", "url": "url",
              "device": None}
GENERIC_KINDS = ("text", "string")


def stated_value_classes(text: str | None) -> set:
    """Value-kind classes named by the audit VALUE_KIND matches of the text (not the whole text)."""
    out = set()
    for m in AU.VALUE_KIND.finditer(text or ""):
        s = m.group(0).lower()
        if s.startswith("<"):          # a placeholder (<COLS>): no class claim
            continue
        if "one of" in s or "values" in s:
            out.add("enum")
            continue
        c = _type_word_class(s)
        if c:
            out.add(c)
    return out


def aspects_for(kind: str, text: str, fields: dict, anchor_text: str, variant: str) -> dict:
    """The kind's required aspects (protocol 26 §3 aspect column) as booleans + required list.

    An aspect that depends on the evidence (a default, an interaction, a precedence, a format)
    is required only where the anchor or the record's field carries it (precision rule P4)."""
    t = text or ""
    a = (anchor_text or "")
    strict_def = variant == "ling-gate-v1.2"
    out = {"present": {}, "required": [], "n/a": []}

    def need(name, ok, req=True):
        out["present"][name] = bool(ok)
        if req:
            out["required"].append(name)
        else:
            out["n/a"].append(name)

    if kind == "card.description":
        sents = split_sentences(t)
        first = " ".join(sents[0].split()[:30]) if sents else ""
        ok_purpose = bool(AU.starts_with_verb(first) or has_verb(first) or PURPOSE.search(first))
        need("purpose", ok_purpose)
        later = sents[1:]
        ok_mech = any(AU.starts_with_verb(s) or has_verb(s, 8) or re.search(
            r"\b(is|are|by|through|using|with|which|that|when|if)\b", s) for s in later)
        need("mechanism", ok_mech, req=words(t) >= 60)
        lits = {x.lower() for x in literals_in(t)}
        need("named_options", len(lits) >= 3, req=len({x.lower() for x in literals_in(a)}) >= 3)
        io = DL.io_statements(t)
        need("inputs_outputs", io["has_input"] or io["has_output"], req=bool(IO_VERB.search(a)))
        need("caveats", bool(CAVEAT.search(t)), req=bool(CAVEAT.search(a)))
    elif kind == "card.synopsis":
        need("purpose", bool(AU.starts_with_verb(t) or PURPOSE.search(t)))
        need("operand_class", len(t.split()) >= 3)
        need("one_sentence", len(split_sentences(t)) <= 2)
        lits = set(re.findall(r"(?<![\w-])--?[A-Za-z][\w-]*", t))
        need("no_option_list", len(lits) < 2, req=False)
    elif kind == "card.usage":
        need("invocation", bool(fields.get("invocations")) or t.strip().startswith((".", "/", "/usr", "/bin"))
             or bool(fields.get("program") and fields["program"].split()[0] in t.split()[:1]))
        inv = fields.get("invocations") or []
        need("invocation_count", (1 <= len(inv) <= 3) if inv else len(split_sentences(t)) <= 4, req=bool(inv))
    elif kind == "card.outcome":
        eff = fields.get("effects") or []
        need("primary_effect", bool(eff) or bool(re.search(r"\b(stdout|standard output|file|writes?|creates?|"
                                                            r"modif|state|no effect|prints?)\b", t, re.I)))
        need("exit_status", bool(fields.get("exit")) or bool(re.search(
            r"\b(exit|status|return(s)? (?:code|status|value))\b", t, re.I)))
        need("side_effects", bool(fields.get("effects")) or bool(re.search(
            r"\b(files?|writes?|creates?|deletes?|modif|network|signal|stdout|stderr)\b", t, re.I)))
    elif kind == "option.label":
        need("word", 1 <= len(t.split()) <= 3)
        need("no_placeholder", not t.strip().lower().startswith("short-"))
        need("kebab", bool(re.match(r"^[a-z0-9]+(-[a-z0-9]+)*$", t.strip())))
    elif kind == "option.description":
        need("action_verb", verb_initial(t) if variant in ("ling-gate-v1.1", "ling-gate-v1.2")
             else AU.starts_with_verb(t))
        valued = fields.get("arity") not in (None, "nullary") or bool(fields.get("value_kind"))
        need("value_kind", _opt_value_kind(t) or bool(fields.get("value_kind") and _opt_value_kind(t)), req=valued)
        need("default", bool(AU.DEFAULT.search(t)) or fields.get("default") not in (None, ""),
             req=anchor_states_default(a, strict_def) or fields.get("default") not in (None, ""))
        need("interaction", bool(AU.INTERACTION.search(t)), req=bool(INTERACTION_STRONG.search(a)))
    elif kind == "option.value_description":
        need("kind", _opt_value_kind(t) or bool(_type_word_class(t)) or bool(fields.get("value_kind") and _type_word_class(t)))
        opt_desc = fields.get("option_description")
        need("differs_from_option", (not opt_desc) or t.strip() != opt_desc.strip(), req=bool(opt_desc))
    elif kind == "env_var":
        need("meaning", words(t) >= 4 and bool(re.search(
            r"\b(is|are|set|sets|specifies|controls|determines|defines|indicates|name|names|holds?|"
            r"contains?|provides?|used|selects?|changes?|lists?|prefix|suffix|points?)\b", t, re.I)))
        need("type_stated", bool(AU.ENV_TYPE.search(t)) or has_value(fields.get("kind"))
             and str(fields.get("kind")).lower() != "string")
        need("effect", bool(AU.ENV_EFFECT.search(t)) or (strict_def and bool(ENV_EFFECT_STEM.search(t))))
        need("default_stated", has_value(fields.get("default")) or bool(AU.DEFAULT.search(t)),
             req=(variant != "ling-gate-v1.2") or has_value(fields.get("default"))
             or anchor_states_default(a, strict_def))
        need("precedence", bool(AU.PRECEDENCE.search(t)), req=bool(AU.PRECEDENCE.search(a)))
        need("read_when", bool(re.search(r"\b(when|if|after|before|during|while|on)\b", t, re.I)), req=False)
    elif kind == "config_path":
        need("what_read", bool(AU.CONFIG_WHAT_READ.search(t)) and words(t) >= 4)
        need("format", bool(has_value(fields.get("format"))) or bool(AU.CONFIG_FORMAT.search(t)),
             req=(variant != "ling-gate-v1.2") or has_value(fields.get("format"))
             or bool(AU.CONFIG_FORMAT.search(a)))
        need("role_access", has_value(fields.get("role")) or has_value(fields.get("access")), req=False)
        need("precedence", bool(AU.PRECEDENCE.search(t)), req=bool(AU.PRECEDENCE.search(a)))
        need("default", bool(AU.DEFAULT.search(t)),
             req=anchor_states_default(a, strict_def) or has_value(fields.get("default")))
    elif kind == "system_knob":
        need("meaning", words(t) >= 4 and bool(re.search(
            r"\b(is|are|sets?|specifies|controls|determines|defines|indicates|enables?|disables?|holds?|"
            r"contains?|provides?|used|selects?|changes?|configures?|limits?|names?|says?|say|choose|"
            r"allow|allows|use|uses|adding|this|these)\b", t, re.I)))
        need("type_units", bool(AU.ENV_TYPE.search(t)) or bool(AU.CONFIG_FORMAT.search(t))
             or bool(re.search(r"\b(format|file|line|key|entry|directory|integer|boolean|string|path|"
                               r"list|bitmask|bytes|seconds|milliseconds|numeric|value)\b", t, re.I))
             or bool(has_value(fields.get("type"))) or bool(has_value(fields.get("knob_kind"))))
        need("layer", has_value(fields.get("layer")) or bool(LAYER_RE.search(t)))
        need("default", has_value(fields.get("default")) or bool(AU.DEFAULT.search(t)),
             req=has_value(fields.get("default")) or bool(anchor_states_default(a, strict_def)))
        need("precedence", bool(AU.PRECEDENCE.search(t)),
             req=bool(AU.PRECEDENCE.search(a)) or has_value(fields.get("precedence")))
        need("enumerator", bool(has_value(fields.get("enumerator"))) or bool(re.search(
            r"(\bsysctl\b|\bdefaults read\b|\bsystemctl show\b|\blaunchctl\b|\bplutil\b|\bscutil\b|"
            r"\bcat\b|\bget\b|\bread\b|\bquery\b|\benumerate|\bdump\b)", t, re.I)),
            req=has_value(fields.get("enumerator")))
        need("volatility", has_value(fields.get("volatility"))
             or bool(re.search(r"\b(static|slow|dynamic|volatile)\b", t, re.I)))
    elif kind == "graph_node_type":
        need("category", bool(AU.starts_with_verb(t) or PURPOSE.search(t)))
        need("denotes", bool(re.search(r"\b(is|are|denotes?|represents?|records?|names?)\b", t, re.I)))
        need("example", bool(literals_in(t)))
    elif kind == "graph_edge_type":
        need("direction", bool(re.search(r"->|→|\bfrom\b.*\bto\b", t)))
        need("relation", bool(AU.starts_with_verb(t) or re.search(r"\b\w+s\b", t)))
        need("cardinality", bool(re.search(r"\b(one[- ]to[- ](one|many)|many[- ]to[- ](one|many)|"
                                           r"1[:n]1|1[:n]n|n[:n]1|n[:n]n)\b", t, re.I)))
    elif kind == "query_verb":
        need("returns", bool(re.search(r"\b(returns?|selects?|lists?|yields?|gives?|projects?)\b", t, re.I)))
        need("inputs", bool(re.search(r"\b(given|takes?|input|inputs|argument|arguments|parameter|parameters|"
                                      r"by|with|from)\b", t, re.I)))
        need("scope", bool(re.search(r"\b(card|program|family|corpus|whole|all|one|single)\b", t, re.I)))
    elif kind == "intent_class":
        need("goal", bool(AU.starts_with_verb(t) or PURPOSE.search(t)))
        need("action_class", bool(re.search(r"\b(list|read|write|search|transform|connect|create|delete|"
                                            r"modify|inspect|run)\w*\b", t, re.I)))
        need("utterance", bool(re.search(r"[\"“'«]|e\.g\.|for example", t)))
    elif kind == "error_class":
        need("when_raised", bool(re.search(r"\b(when|if|fails?|raised|upon|on|whenever)\b", t, re.I)))
        need("meaning", words(t) >= 4)
        need("remedy", bool(re.search(r"\b(try|use|run|check|install|set|pass|specify|verify|ensure|"
                                      r"see|consider|retry|fix|avoid)\b", t, re.I)))
    elif kind == "example":
        toks = t.split()
        need("command", len(toks) >= 2 and bool(re.search(r"[-./\w]", toks[0])))
        need("gloss", len(toks) >= 4)
        cards_forms = {str(x).lower() for x in (fields.get("card_forms") or [])}
        if cards_forms:
            used = {m.group(1).lower() for m in re.finditer(r"(?<![\w-])(--?[A-Za-z][\w-]*)", t)}
            unknown = sorted(used - cards_forms - {x.lower() for x in (fields.get("forms") or [])})
            need("closed_world", not unknown)
    elif kind == "lexicon_term":
        need("definition", words(t) <= 30 and bool(re.search(r"\b(is|are|means?|refers?|denotes?|a|an|the)\b", t, re.I)))
        need("use", bool(re.search(r"[\"“'«]|e\.g\.|for example|as in", t)))
    else:
        need("has_text", words(t) > 0)
    out["missing"] = [k for k in out["required"] if not out["present"].get(k)]
    return out


# --------------------------------------------------------------------------- G-L6 agreement
def agreement_violations(kind: str, text: str, fields: dict, anchor_text: str,
                         variant: str = GATE_VERSION) -> list[str]:
    """A default, kind, precedence or role stated in the text must equal the record's field."""
    v = []
    t = text or ""
    a = anchor_text or ""
    f = fields or {}
    v12 = variant == "ling-gate-v1.2"

    # --- default stated with a literal value ("default is X", "defaults to X", "default: X")
    m = re.search(r"\bdefaults?\s+(?:value\s+)?(?:is|are|to|:|=)\s*(?:the\s+)?[\"“']?([A-Za-z0-9_./:+~-]+)", t, re.I)
    if m:
        val = m.group(1).rstrip(".,;:")
        if v12:
            fdef = simple_literal(f.get("default"))
            if val.lower() in NEGATION_VALUE_WORDS:
                pass                  # "default is not stated", "default: n/a", "default is a string": no literal claim
            elif fdef is not None:
                if val.lower() not in fdef.lower() and fdef.lower() not in val.lower():
                    v.append(f"default '{val}' stated but field.default is '{f.get('default')}'")
            elif not anchor_states_default(a):
                v.append(f"default '{val}' stated but the record has no default and the anchor states none")
        else:
            fdef = f.get("default")
            if fdef not in (None, "", []):
                fdef_s = str(fdef)
                if val.lower() not in fdef_s.lower() and fdef_s.lower() not in val.lower():
                    v.append(f"default '{val}' stated but field.default is '{fdef}'")
            elif not anchor_states_default(a):
                v.append(f"default '{val}' stated but the record has no default and the anchor states none")
    # "default is X" where field.default exists but X not mentioned anywhere in the text
    fdef_s = (simple_literal(f.get("default")) if v12 else f.get("default"))
    if fdef_s not in (None, "", []) and AU.DEFAULT.search(t):
        dv = str(fdef_s)
        if len(dv) >= 2 and dv.lower() not in t.lower() and not re.search(r"\bdefaults?\b", t, re.I):
            v.append(f"field.default '{dv}' not stated in the text")

    # --- option value kind
    if kind == "option.description" and f.get("value_kind"):
        decl = KIND_CLASS.get(str(f["value_kind"]).lower(), None)
        stated = stated_value_classes(t)
        CONFLICT_CLASSES = ("number", "enum", "boolean", "time", "port")
        if stated and decl and decl not in stated and decl in CONFLICT_CLASSES and (stated & set(CONFLICT_CLASSES)):
            v.append(f"value kind '{f['value_kind']}' declared but the text names a '{'/'.join(sorted(stated & set(CONFLICT_CLASSES)))}' value")
        vname = f.get("value_name")
        named = bool(vname and re.search(r"<?" + re.escape(str(vname)) + r">?", t))
        if not stated and decl and decl in CONFLICT_CLASSES and not named and not _opt_value_kind(t):
            v.append(f"value kind '{f['value_kind']}' declared but the text states no value kind")
    # --- option enum members named in "one of ..." must be in fields.enum_values
    if kind == "option.description" and f.get("enum_values"):
        members = set(x.lower() for x in f["enum_values"] if isinstance(x, str))
        mm = re.search(r"\b(?:one of|values are|can be|either)\s+([^.;]{3,200})", t, re.I)
        if mm and members:
            for tok in re.findall(r"[A-Za-z][A-Za-z0-9_.+-]*", mm.group(1)):
                if len(tok) < 2:
                    continue
                if tok.lower() in members or tok.lower() in a.lower():
                    continue
                if tok.lower() in ("the", "and", "or", "a", "an", "its", "their", "this", "that", "value", "values"):
                    continue
                v.append(f"enum member '{tok}' not in field.enum_values")
    # --- env kind vs a stated type word
    if kind == "env_var" and f.get("kind") not in (None, "string"):
        stated = _type_word_class(t)
        decl = KIND_CLASS.get(str(f["kind"]).lower())
        if stated and decl and stated != decl:
            v.append(f"env kind '{f['kind']}' declared but the text says '{stated}'")
    # --- config role / access
    if kind == "config_path":
        for fld, table in (("role", ROLE_WORDS), ("access", ACCESS_WORDS)):
            val = f.get(fld)
            if not val or (v12 and str(val) not in table):
                continue                  # v1.2: no vocabulary row for this declared value: no conflict to test
            val = str(val)
            for name, words_ in table.items():
                if name == val:
                    continue
                if any(re.search(r"\b" + re.escape(w) + r"\b", t, re.I) for w in words_):
                    v.append(f"{fld} '{val}' declared but the text names '{name}'")
                    break
    # --- knob layer / volatility
    if kind == "system_knob":
        if f.get("layer"):
            layers = LAYER_RE.findall(t)
            for lay in layers:
                if lay != f["layer"]:
                    v.append(f"layer '{lay}' stated but field.layer is '{f['layer']}'")
        if f.get("volatility"):
            for w in VOLATILITY_WORDS:
                if w != str(f["volatility"]).lower() and re.search(r"\b" + w + r"\b", t, re.I):
                    v.append(f"volatility '{w}' stated but field.volatility is '{f['volatility']}'")
                    break
    # --- card: available_words / name are structural, nothing to disagree
    return v


# --------------------------------------------------------------------------- G-L7 labels
LABEL_RE = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")


def label_violations(kind: str, text: str, fields: dict) -> list[str]:
    if kind != "option.label":
        return []
    v = []
    lab = (text or "").strip() or str(fields.get("label") or "")
    if not lab:
        return ["label is empty"]
    if lab.lower().startswith("short-"):
        v.append(f"placeholder label '{lab}'")
    if not LABEL_RE.match(lab):
        v.append(f"label '{lab}' is not kebab-case")
    if not (1 <= len(lab.split()) <= 3):
        v.append(f"label '{lab}' is {len(lab.split())} words (1-3)")
    peers = fields.get("card_labels")
    if isinstance(peers, list) and peers.count(lab) > 1:
        v.append(f"label '{lab}' is not unique in the card ({peers.count(lab)}x)")
    return v


# --------------------------------------------------------------------------- the gate
def gate_record(rec: dict, floors: dict | None = None, peers: DuplicateIndex | None = None,
                variant: str = GATE_VERSION, anchor_text: str | None = None) -> dict:
    """Gate one asset. Returns the protocol §2 blocks: gate, metrics, aspects, floor."""
    if variant not in GATE_VERSIONS:
        raise ValueError(f"unknown gate rule version {variant!r}")
    floors = floors or load_floors()
    kind = rec.get("kind") or ""
    text = rec.get("text") or ""
    fields = rec.get("fields") or {}
    anchor = rec.get("anchor") or {}
    a = anchor_text if anchor_text is not None else (anchor.get("quote") or "")
    if anchor_text is None and kind == "card.description" and rec.get("document"):
        a = rec["document"]                     # P-desc-card anchor is the document window
    subject = rec.get("subject") or {}
    available = fields.get("available_words")
    if available is None:
        available = rec.get("available_words")
    band = floor_for(floors, kind, available)
    gg = floors.get("global_gate") or {}
    sup_conf = gg.get("sentence_support") or {}
    mean_min = float(sup_conf.get("mean_min", 0.80))
    drop_below = float(sup_conf.get("per_sentence_drop_below", 0.6))

    n_words = words(text)
    failures: list[str] = []
    rules: dict = {}

    # ---- G-L1 length -----------------------------------------------------
    below = n_words < band["min"]
    above = n_words > band["max"]
    gl1 = {"pass": not (below or above), "words": n_words, "min": band["min"], "max": band["max"],
           "below_floor": below, "above_cap": above, "short_of_target": bool(band["short_of_target"])}
    if below:
        failures.append(f"G-L1 below_floor ({n_words} < {band['min']})")
    if above:
        failures.append(f"G-L1 above_cap ({n_words} > {band['max']})")
    rules["G-L1"] = gl1

    # ---- G-L2 support ----------------------------------------------------
    mode = "strict"
    short_anchor = words(a) < SHORT_ANCHOR_WORDS
    if variant in ("ling-gate-v1.1", "ling-gate-v1.2") and short_anchor:
        mode = "loose"
    leniency = variant == "ling-gate-v1.2" and words(a) < LENIENCY_WORDS
    ev_vocab = ""
    if variant == "ling-gate-v1.2" and short_anchor:
        ev_vocab = field_vocab(fields)
    sup_anchor = (a + "\n" + ev_vocab) if ev_vocab else a
    sup = score_support(text, sup_anchor, mode=mode, drop_below=drop_below, leniency=leniency)
    gl2_pass = sup["mean"] >= mean_min
    gl2 = {"pass": gl2_pass, "mode": mode, "mean": sup["mean"], "mean_all_sentences": sup["mean_all_sentences"],
           "mean_raw": sup["mean_raw"], "leniency": sup["leniency"],
           "evidence_fields": bool(ev_vocab),
           "n_sentences": sup["n_sentences"], "n_kept": sup["n_kept"], "n_dropped": len(sup["dropped"]),
           "dropped": [{"sentence": d["sentence"][:200], "score": d["score"]} for d in sup["dropped"]],
           "sentences_ge_08": sup["sentences_ge_08"], "threshold": mean_min, "drop_below": drop_below}
    if not gl2_pass:
        failures.append(f"G-L2 support {sup['mean']} < {mean_min}"
                        + (f" (dropped {len(sup['dropped'])}/{sup['n_scored']} sentences < {drop_below})"
                           if sup["dropped"] else ""))
    rules["G-L2"] = gl2

    # ---- G-L3 closed-world terms ----------------------------------------
    low = a.lower()
    forms = allowed_forms(fields, rec)
    lcls = literal_classes(text)
    lits = sorted(set(x[0] for x in lcls))
    invented, quoted_loose = [], []
    for lit, cls in sorted(set(lcls)):
        ll = lit.lower()
        if ll in low or ll in forms or ll.lstrip("-").lower() in low:
            continue
        if ll.lstrip("/").lower() in low and "/" in ll:      # a path inside a documented directory
            continue
        if not g3_is_term(lit, cls):
            quoted_loose.append(lit)
            continue
        invented.append(lit)
    lit_max = int((gg.get("invented_terms") or {}).get("max", 0))
    gl3_pass = len(invented) <= lit_max
    gl3 = {"pass": gl3_pass, "literals": lits, "invented": invented, "invented_max": lit_max,
           "quoted_phrases_not_in_anchor": sorted(set(quoted_loose)),
           "literal_support": round(1.0 - (len(invented) / len(lits)), 3) if lits else 1.0}
    if not gl3_pass:
        failures.append(f"G-L3 invented {invented[:8]}")
    rules["G-L3"] = gl3

    # ---- G-L4 aspects ----------------------------------------------------
    asp = aspects_for(kind, text, fields, a, variant)
    gl4_pass = not asp["missing"]
    rules["G-L4"] = {"pass": gl4_pass, "present": asp["present"], "required": asp["required"],
                     "missing": asp["missing"]}
    for m in asp["missing"]:
        failures.append(f"G-L4 aspect {m} missing")

    # ---- G-L5 no template / no near-duplicate ----------------------------
    norm = normalize(text)
    tmpl = any(normalize(x) == norm or normalize(x) in norm and len(normalize(x)) >= 40
               for x in TEMPLATES) if norm else False
    nears = peers.near(text, exclude=rec.get("record_id")) if peers else []
    dh = dup_hash(text)
    gl5_pass = not tmpl and not nears
    gl5 = {"pass": gl5_pass, "template": tmpl, "dup_hash": dh, "near_duplicates": nears[:5]}
    if tmpl:
        failures.append("G-L5 template text")
    if nears:
        failures.append(f"G-L5 near-duplicate of {nears[0]['record_id']} (j={nears[0]['jaccard']})")
    rules["G-L5"] = gl5

    # ---- G-L6 declared-field agreement -----------------------------------
    viol = agreement_violations(kind, text, fields, a, variant)
    rules["G-L6"] = {"pass": not viol, "violations": viol}
    for x in viol:
        failures.append(f"G-L6 {x}")

    # ---- G-L7 label validity ---------------------------------------------
    lv = label_violations(kind, text, fields)
    rules["G-L7"] = {"pass": not lv, "violations": lv, "applicable": kind == "option.label"}
    for x in lv:
        failures.append(f"G-L7 {x}")

    # ---- status ----------------------------------------------------------
    soft = (below or band["short_of_target"]) if below else False
    hard_failures = [f for f in failures if not f.startswith("G-L1 below_floor")]
    if not failures:
        status = "pass"
    elif not hard_failures and below:
        status = "below_floor"
    else:
        status = "rejected"

    gate = {"rule_version": variant, "pass": not failures, "status": status, "failures": failures,
            "rules": rules}
    aspects_flat = {k: v for k, v in asp["present"].items() if k in asp["required"]}
    metrics = {
        "words": n_words, "chars": len(text), "sentences": sup["n_sentences"],
        "mean_sentence_support": sup["mean"], "support_mode": mode,
        "support_leniency": sup["leniency"], "mean_sentence_support_raw": sup["mean_raw"],
        "sentences_ge_08": sup["sentences_ge_08"],
        "invented_terms": invented, "literals": lits, "literal_support": gl3["literal_support"],
        "dup_hash": dh,
    }
    floor = {"min": band["min"], "max": band["max"], "target": band.get("target"),
             "available_words": available, "below_floor": below, "above_cap": above,
             "short_of_target": bool(band["short_of_target"])}
    return {"gate": gate, "metrics": metrics, "aspects": aspects_flat, "floor": floor,
            "support_detail": {"dropped": gl2["dropped"], "kept_text": sup["kept_text"]}}


def apply_gate(rec: dict, floors: dict | None = None, peers: DuplicateIndex | None = None,
               variant: str = GATE_VERSION, anchor_text: str | None = None) -> dict:
    """Return a copy of `rec` with gate, metrics, aspects, floor, text_sha256 and review set."""
    res = gate_record(rec, floors=floors, peers=peers, variant=variant, anchor_text=anchor_text)
    out = dict(rec)
    out["gate"] = res["gate"]
    out["metrics"] = res["metrics"]
    out["aspects"] = res["aspects"]
    out["floor"] = res["floor"]
    out["text_sha256"] = text_hash(rec.get("text"))
    st = res["gate"]["status"]
    out["review"] = {"status": {"pass": "auto-accepted", "below_floor": "auto-accepted",
                                "rejected": "needs_review"}[st],
                     "by": f"lingual/gate.py:{variant}",
                     "at": rec.get("review", {}).get("at") if isinstance(rec.get("review"), dict) else None}
    return out


if __name__ == "__main__":  # tiny self-check: gate a stored release record
    import argparse
    ap = argparse.ArgumentParser(description="gate one or more asset JSONL files")
    ap.add_argument("files", nargs="+")
    ap.add_argument("--variant", default=GATE_VERSION)
    a = ap.parse_args()
    F = load_floors()
    for fn in a.files:
        idx = DuplicateIndex()
        rows = [json.loads(l) for l in open(fn) if l.strip()]
        for r in rows:
            idx.add(r.get("record_id") or r.get("subject", {}).get("id") or "", r.get("text"))
        npass = 0
        for r in rows:
            res = gate_record(r, floors=F, peers=idx, variant=a.variant)
            npass += res["gate"]["pass"]
            print(r.get("record_id"), res["gate"]["status"], res["gate"]["failures"][:3])
        print(f"{fn}: {npass}/{len(rows)} pass ({a.variant})")
