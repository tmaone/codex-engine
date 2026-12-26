#!/usr/bin/env python3
"""lingual/context.py — protocol 26 §4b–§4d: context plans, textual sectioning, on-demand auxiliaries.

A **context plan** (`ctxplan-v1/<kind>`) says which evidence the producer is shown for one kind,
as an ordered list of named blocks:

  * one **main block** — the defining evidence (the gate's support anchor);
  * **additional blocks**, each with a role, a source and a char budget, included by a rule:
      - `evidence`    fed to the producer and part of the support anchor (OPTIONS span, ENVIRONMENT,
                      FILES, EXAMPLES, EXIT STATUS, a related option's block …)
      - `named-items` fed to the producer and part of the support anchor, but structured names or
                      vendor descriptions (the card's options[] index, sibling tag lines, a T7 spec)
      - `pointers` / `metadata` / `aux` — kept in the store, **never fed** to the producing model;
                      assembled only when the runtime dispatches the item (protocol 26 §4d).

The asset never stores glued prose: `context_record(plan)` records the plan id, the block ids,
sources, budgets, char counts and sha256s; the blocks are rebuilt from the record/provenance by
this module (deterministic) at produce or dispatch time.  §6 stands: the produced text is free
prose validated after generation; sectioning is about *context*, never about gluing fields.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sqlite3

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PLAN_VERSION = "ctxplan-v1"
ROLES = ("main", "evidence", "named-items", "pointers", "metadata", "aux")
FEED_ROLES = ("main", "evidence", "named-items")
DISPATCH_ROLES = ("pointers", "metadata", "aux")

# man section headings a rendered page may carry (uppercase, column 0)
MAN_SECTIONS = {
    "NAME", "LIBRARY", "SYNOPSIS", "DESCRIPTION", "OPTIONS", "ARGUMENTS", "COMMANDS", "FUNCTIONS",
    "DEPRECATED", "EXIT STATUS", "RETURN VALUE", "ERRORS", "ENVIRONMENT", "FILES", "ATTRIBUTES",
    "VERSIONS", "CONFORMING TO", "NOTES", "CAVEATS", "BUGS", "EXAMPLES", "AUTHORS", "AUTHOR",
    "REPORTING BUGS", "COPYRIGHT", "SEE ALSO", "HISTORY", "STANDARDS", "AVAILABILITY",
    "DIAGNOSTICS", "EXTRA", "VERSION", "SECURITY", "LIMITATIONS", "BACKGROUND", "OVERVIEW",
    "USAGE", "GENERAL OPTIONS", "OPERANDS", "FILES AND CONFIGURATION", "CONFIGURATION FILES",
}

# --------------------------------------------------------------------------- the plans (§4b)
# block spec: id, role, feed ("feed" | "on-demand"), source, budget (chars), rule (human text)
def _b(bid, role, source, budget, rule, feed="feed"):
    return {"id": bid, "role": role, "feed": feed, "source": source, "budget": budget, "rule": rule}


PLANS = {
    "card.description": {
        "main": _b("name_synopsis_desc", "main", "doc:NAME + SYNOPSIS + DESCRIPTION (first paragraph(s))",
                   1600, "always; the page's NAME, SYNOPSIS and the opening of DESCRIPTION at a paragraph boundary"),
        "additional": [
            _b("description_rest", "evidence", "doc:DESCRIPTION beyond the main paragraphs", 3000,
               "if DESCRIPTION continues past the main block"),
            _b("options_span", "evidence", "doc:OPTIONS", 3000, "if the section exists (head at a block boundary)"),
            _b("options_index", "named-items", "card.options[] (forms + label)", 1000,
               "if the card has options; up to 40 lines"),
            _b("environment", "evidence", "doc:ENVIRONMENT | card.env_vars[]", 600, "if present"),
            _b("files", "evidence", "doc:FILES | card.config_files[]", 600, "if present"),
            _b("examples", "evidence", "doc:EXAMPLES", 1000, "if the section exists"),
            _b("exit_status", "evidence", "doc:EXIT STATUS", 400, "if the section exists"),
            _b("help_output", "evidence", "programs/<snap>/<help file> (head)", 1200,
               "if the man page is thin (< 200 words in the main block) and a help capture exists"),
            _b("completion_spec", "named-items", "claims: carapace/fig has_description for the program's options", 600,
               "if the claims ledger holds completion descriptions for the program"),
            _b("see_also", "pointers", "doc:SEE ALSO", 400, "never fed; runtime dispatch only", feed="on-demand"),
            _b("package_metadata", "metadata", "card.program{owner,version,kind,class} + claims cards/card_meta", 300,
               "never fed; runtime dispatch only", feed="on-demand"),
        ],
    },
    "option.description": {
        "main": _b("option_span", "main", "doc:OPTIONS block of the option (anchors.option_anchor)", 1400,
                   "always; the option's own quote span, extended past a bare tag line"),
        "additional": [
            _b("option_neighbours", "named-items", "card.options[] neighbours: forms only", 300,
               "if the card lists the option; up to 4 tag lines before and after"),
            _b("help_span", "evidence", "programs/<snap>/<help file> line of the option", 400,
               "if a help capture carries the option and the anchor is a man span"),
            _b("related_env_files", "evidence", "card.env_vars[] / card.config_files[] naming the option", 300,
               "if a record's related_option is one of the option's forms"),
            _b("completion_spec", "evidence", "claims: carapace/fig has_description/has_value_domain for the option", 300,
               "if the claims ledger holds the option"),
            _b("program", "aux", "card.program + card.synopsis", 160, "never fed; runtime dispatch only",
               feed="on-demand"),
            _b("package_metadata", "metadata", "card.program{owner,version} + claims cards/card_meta", 200,
               "never fed; runtime dispatch only", feed="on-demand"),
        ],
    },
    "env_var": {
        "main": _b("env_block", "main", "doc:ENVIRONMENT block of the variable (anchors.field_block_anchor)", 1000,
                   "always; NAME line + tag + paragraph"),
        "additional": [
            _b("program", "evidence", "doc:NAME line / card.synopsis", 160, "always when the page gives a NAME line"),
            _b("related_option", "evidence", "card.options[related_option] span or record description", 500,
               "if fields.related_option names an option of the card"),
            _b("siblings", "named-items", "card.env_vars[] names", 200, "if the card lists other env vars; names only"),
            _b("files", "evidence", "doc:FILES | card.config_files[] naming the variable", 300,
               "if a config record mentions the variable"),
            _b("package_metadata", "metadata", "card.program{owner,version} + claims cards/card_meta", 200,
               "never fed; runtime dispatch only", feed="on-demand"),
        ],
    },
    "config_path": {
        "main": _b("files_block", "main", "doc:FILES block of the path (anchors.field_block_anchor)", 1000,
                   "always; NAME line + tag + paragraph"),
        "additional": [
            _b("program", "evidence", "doc:NAME line / card.synopsis", 160, "always when the page gives a NAME line"),
            _b("related_option", "evidence", "card.options[] option whose text names the path", 500,
               "if an option of the card names the path or fields.related_option is set"),
            _b("siblings", "named-items", "card.config_files[] paths", 200, "if the card lists other paths; names only"),
            _b("environment", "evidence", "card.env_vars[] naming the path", 300, "if an env record mentions the path"),
            _b("package_metadata", "metadata", "card.program{owner,version} + claims cards/card_meta", 200,
               "never fed; runtime dispatch only", feed="on-demand"),
        ],
    },
    "system_knob": {
        "main": _b("knob_record", "main", "replicated claim: has_description (+ has_type, has_default, has_summary)", 1200,
                   "always; the T7 description and its declared lines"),
        "additional": [
            _b("knob_spec", "evidence", "replicated claim: has_field (kconfig prompt/depends/location, sysctl doc_path, nix location)", 400,
               "if a has_field record exists; long dependency sexps dropped"),
            _b("knob_example", "evidence", "replicated claim: has_example", 300, "if present"),
            _b("enumerator", "named-items", "T2 enumerator card options[] (sysctl, defaults, nix-env …)", 300,
               "if the knob kind has a mapped enumerator card in the snapshot"),
            _b("siblings", "named-items", "knobs of the same source with the same prefix", 200,
               "if present; names only, up to 6"),
            _b("package_metadata", "metadata", "claim: licence/tier metadata", 200,
               "never fed; runtime dispatch only", feed="on-demand"),
        ],
    },
    # ---- the remaining kinds: main block + declared fields only (no additional fed block yet)
    "card.synopsis": {"main": _b("record_fields", "main", "card.program + card.description (first sentences)", 600, "always"),
                      "additional": []},
    "card.usage": {"main": _b("synopsis_usage", "main", "doc:SYNOPSIS + card.usage.invocations", 600, "always"),
                   "additional": []},
    "card.outcome": {"main": _b("effects_exit", "main", "doc:EXIT STATUS + card.outcome.effects", 800, "always"),
                     "additional": []},
    "option.label": {"main": _b("option_span", "main", "doc:OPTIONS block tag line", 300, "always"),
                     "additional": []},
    "option.value_description": {"main": _b("value_span", "main", "doc:option span (value constraint)", 800, "always"),
                                 "additional": []},
    "graph_node_type": {"main": _b("type_row", "main", "graph node type table row + one instance id", 400, "always"),
                        "additional": []},
    "graph_edge_type": {"main": _b("type_row", "main", "graph edge type table row + one instance edge", 400, "always"),
                        "additional": []},
    "query_verb": {"main": _b("verb_spec", "main", "query catalogue row (inputs, returned columns)", 400, "always"),
                   "additional": []},
    "intent_class": {"main": _b("class_row", "main", "runtime class row + one utterance", 400, "always"),
                     "additional": []},
    "error_class": {"main": _b("error_text", "main", "program error message + exit code", 600, "always"),
                    "additional": []},
    "example": {"main": _b("command_gloss", "main", "example command + card option forms", 400, "always"),
                "additional": []},
    "lexicon_term": {"main": _b("term_instances", "main", "term's instances in the corpus", 300, "always"),
                     "additional": []},
}

KIND_ALIAS = {"option.value_description": "option.value_description"}


def plan_id(kind: str) -> str:
    return f"{PLAN_VERSION}/{kind}"


def plan_spec(kind: str) -> dict:
    if kind not in PLANS:
        raise KeyError(f"no context plan for kind {kind!r}")
    return PLANS[kind]


def _sha(text: str) -> str:
    return hashlib.sha256((text or "").encode("utf-8")).hexdigest()[:16]


def _cut(text: str, budget: int) -> str:
    """Cut at a whitespace boundary (never mid-token, no ellipsis token)."""
    text = (text or "").strip()
    if len(text) <= budget:
        return text
    c = text[:budget]
    i = max(c.rfind("\n"), c.rfind(" "))
    return (c[:i] if i > budget // 2 else c).rstrip()


# --------------------------------------------------------------------------- sectioning (§4d)
def section_split(text: str) -> list[dict]:
    """Split a rendered man-page text into named sections. Returns [{name, start, end, text}]."""
    lines = (text or "").splitlines(keepends=True)
    offs, pos = [], 0
    for ln in lines:
        offs.append(pos)
        pos += len(ln)
    heads = []
    for i, ln in enumerate(lines):
        s = ln.strip()
        # a heading is a short standalone line at column 0, blank-line separated, whose upper form
        # is a man section name (mandoc prints some pages' headings as "Name" / "Synopsis")
        if s and len(s) <= 26 and s.upper() in MAN_SECTIONS and not ln[:1].isspace() and not s.endswith("."):
            prev_blank = i == 0 or not lines[i - 1].strip()
            if prev_blank:
                heads.append((s.upper(), offs[i]))
    out = []
    for j, (name, st) in enumerate(heads):
        en = heads[j + 1][1] if j + 1 < len(heads) else len(text)
        out.append({"name": name, "start": st, "end": en, "text": text[st:en]})
    return out


def sec(sections: list[dict], *names) -> str:
    for s in sections:
        if s["name"] in names:
            return s["text"].strip()
    return ""


def sec_body(sections: list[dict], *names) -> str:
    """Body of the first matching section with its heading line removed."""
    for s in sections:
        if s["name"] in names:
            t = s["text"].strip()
            first, _, rest = t.partition("\n")
            return rest.strip() if first.strip() == s["name"] else t
    return ""


def sec_all(sections: list[dict], *names) -> str:
    """Several sections joined, each kept with its heading line."""
    return "\n".join(s["text"].strip() for s in sections if s["name"] in names).strip()


def _first_paras(text: str, budget: int) -> tuple[str, str]:
    """Head paragraphs of a text within budget, remainder returned separately."""
    text = (text or "").strip()
    if len(text) <= budget:
        return text, ""
    paras = re.split(r"\n\s*\n", text)
    head, n = [], 0
    for p in paras:
        if head and n + len(p) + 2 > budget:
            break
        head.append(p)
        n += len(p) + 2
    h = "\n\n".join(head).strip()
    rest = text[len(h):].strip()
    return h, rest


# --------------------------------------------------------------------------- block construction
def _blk(bid, role, feed, source, text, budget, rule, reason="", included=True):
    text = text or ""
    return {"id": bid, "role": role, "feed": feed, "source": source, "budget": budget, "rule": rule,
            "chars": len(text), "sha256": _sha(text) if text else None, "text": text,
            "included": bool(text) and included, "reason": reason if not text or not included else ""}


def _card_option_lines(card: dict, limit: int = 40) -> str:
    out = []
    for o in (card.get("options", {}).get("value") or [])[:limit]:
        forms = ", ".join(f.get("form", "") for f in (o.get("forms") or []) if f.get("form"))
        if not forms:
            continue
        lab = o.get("label") or ""
        out.append(f"{forms}  {lab}".rstrip())
    return "\n".join(out)


def _card_option_neighbours(card: dict, opt_index: int, n: int = 4) -> str:
    opts = card.get("options", {}).get("value") or []
    lo, hi = max(0, opt_index - n), min(len(opts), opt_index + n + 1)
    out = []
    for i in range(lo, hi):
        if i == opt_index:
            continue
        forms = ", ".join(f.get("form", "") for f in (opts[i].get("forms") or []) if f.get("form"))
        if forms:
            out.append(forms)
    return "\n".join(out)


def _help_files(card: dict, snap: str, prog: str) -> list[str]:
    """Captured help outputs of the program (data/programs/<snap>/programs/<prog>/help/*.out), largest first."""
    d = os.path.join(REPO, "data", "programs", snap, "programs", prog, "help")
    if not os.path.isdir(d):
        return []
    fs = [os.path.join(d, f) for f in os.listdir(d) if f.endswith(".out")]
    fs.sort(key=lambda p: -os.path.getsize(p))
    return fs


def _help_text(card: dict, snap: str, prog: str, budget: int) -> str:
    for p in _help_files(card, snap, prog)[:2]:
        try:
            t = open(p, errors="replace").read()
        except Exception:
            continue
        if t.strip():
            return _cut(t, budget)
    return ""


def _help_option_line(card: dict, snap: str, prog: str, forms: list[str], budget: int) -> str:
    for p in _help_files(card, snap, prog)[:2]:
        try:
            lines = open(p, errors="replace").read().splitlines()
        except Exception:
            continue
        for i, ln in enumerate(lines):
            s = ln.strip()
            if not s or not s.startswith("-"):
                continue
            tok = s.split()[0].rstrip(",")
            if tok in forms:
                return _cut("\n".join(lines[i:i + 3]), budget)
    return ""


def _claims_rows(con, sql: str, args: tuple) -> list[dict]:
    """Read replicated claim values from the claims ledger (offset/length into jsonl files)."""
    if con is None:
        return []
    out = []
    try:
        con.row_factory = sqlite3.Row
        for r in con.execute(sql, args).fetchall():
            try:
                p = r["file"] if os.path.isabs(r["file"]) else os.path.join(REPO, r["file"])
                with open(p, "rb") as f:
                    f.seek(r["offset"])
                    out.append({"predicate": r["predicate"], "value": json.loads(f.read(r["length"]))["value"]})
            except Exception:
                continue
    except Exception:
        return []
    return out


def _completion_for_program(con, family: str, prog: str, budget: int, limit: int = 14) -> str:
    # the claims table stores file/offset/length columns (replicated values live in those files)
    rows = _claims_rows(con, "select predicate, file, offset, length from claims where source_id in ('carapace','fig') "
                             "and predicate='has_description' and subject like ? limit ?",
                        (f"option:{family}:{prog}:%", 40))
    out = []
    for r in rows:
        v = r["value"]
        if isinstance(v, str) and v.strip():
            out.append(v.strip())
        if sum(len(x) for x in out) > budget:
            break
    return _cut("\n".join(out), budget)


def _completion_for_option(con, family: str, prog: str, forms: list[str], label: str | None, budget: int) -> str:
    keys = []
    if label:
        keys.append(label)
    for f in forms:
        if f.startswith("--"):
            keys.append(f[2:])
        elif f.startswith("-") and len(f) == 2:
            keys.append(f"short-{f[1]}")
    vals = []
    for k in keys[:6]:
        rows = _claims_rows(con, "select predicate, file, offset, length from claims where source_id in ('carapace','fig') "
                                 "and subject = ? and predicate in ('has_description','has_value_domain')",
                            (f"option:{family}:{prog}:{k}",))
        if rows:
            for r in rows:
                v = r["value"]
                if isinstance(v, str):
                    vals.append(f"{k}: {v.strip()}" if r["predicate"] == "has_description" else f"{k} values: {v}")
                else:
                    vals.append(f"{k} values: {json.dumps(v)[:160]}")
            if vals:
                break
    return _cut("\n".join(vals), budget)


def _prog_line(card: dict, prog: str, family: str, budget: int = 160) -> str:
    syn = ((card.get("synopsis") or {}).get("value") or {}).get("text") or ""
    syn = re.sub(r"\s+", " ", syn).strip()
    # the card synopsis occasionally carries roff residue of a generated page: keep the first sentence
    syn = re.split(r"(?<=[.!?])\s", syn)[0] if syn else ""
    if re.search(r"\\\\|\\n\[|do-fallback|\*groff|\\\$[0-9]", syn) or len(syn) > 140:
        syn = ""
    return _cut(f"{prog} ({family}): {syn}".strip(), budget)


def _family_of(snap: str) -> str:
    return (snap or "").split("-")[0]


def _default_snap() -> str | None:
    """A current snapshot for lookups that are not tied to a host (enumerator cards)."""
    root = os.path.join(REPO, "data", "cards")
    if not os.path.isdir(root):
        return None
    snaps = sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d)) and d.startswith("ubuntu"))
    return snaps[-1] if snaps else None


# --------------------------------------------------------------------------- builders per kind
def _build_card(src: dict, con=None) -> dict:
    card, snap, prog = src["card"], src["snap"], src["program"]
    fam = src.get("family") or _family_of(snap)
    doc = src.get("document") or ""
    spec = plan_spec("card.description")
    sections = section_split(doc)
    blocks = []
    # main: NAME + SYNOPSIS + DESCRIPTION head
    name_sy = sec_all(sections, "NAME", "SYNOPSIS")
    name_sy = _cut(name_sy, 700) if name_sy else ""
    desc = sec_body(sections, "DESCRIPTION")
    if not name_sy and not desc:
        # no section structure (help-only capture): the head of the document is the main block
        head, rest = _first_paras(doc, spec["main"]["budget"])
        blocks.append(_blk("name_synopsis_desc", "main", "feed", "doc head (no section headers)", head,
                           spec["main"]["budget"], spec["main"]["rule"], reason="no sections"))
        blocks.append(_blk("description_rest", "evidence", "feed", "doc beyond head", _cut(rest, 3000), 3000,
                           "remainder of the document"))
        desc_words = len(head.split())
    else:
        room = spec["main"]["budget"] - len(name_sy) - (len("DESCRIPTION") + 2 if desc else 0)
        head, rest = _first_paras(desc, max(200, room))
        main_txt = "\n".join(x for x in (name_sy.strip(), ("DESCRIPTION\n" + head).strip() if head else "") if x)
        blocks.append(_blk("name_synopsis_desc", "main", "feed", "doc:NAME+SYNOPSIS+DESCRIPTION", main_txt,
                           spec["main"]["budget"], spec["main"]["rule"]))
        blocks.append(_blk("description_rest", "evidence", "feed", "doc:DESCRIPTION (rest)", _cut(rest, 3000),
                           3000, "remaining DESCRIPTION paragraphs"))
        desc_words = len(head.split())
    main_words = desc_words
    thin = desc_words < 60
    # additional (feed)
    blocks.append(_blk("options_span", "evidence", "feed", "doc:OPTIONS", _cut(sec(sections, "OPTIONS", "GENERAL OPTIONS", "COMMANDS"), 3000),
                       3000, "OPTIONS section head"))
    blocks.append(_blk("options_index", "named-items", "feed", "card.options[]", _cut(_card_option_lines(card), 1000),
                       1000, "card options index (forms + label)"))
    env_txt = sec(sections, "ENVIRONMENT") or "\n".join(
        f"{r.get('name')} ({r.get('kind') or 'n/a'})" for r in ((card.get("env_vars") or {}).get("value") or [])[:12])
    blocks.append(_blk("environment", "evidence", "feed", "doc:ENVIRONMENT | card.env_vars[]", _cut(env_txt, 600),
                       600, "ENVIRONMENT section or the card's env records"))
    files_txt = sec(sections, "FILES", "CONFIGURATION FILES") or "\n".join(
        f"{r.get('path')} ({r.get('role') or 'n/a'})" for r in ((card.get("config_files") or {}).get("value") or [])[:12])
    blocks.append(_blk("files", "evidence", "feed", "doc:FILES | card.config_files[]", _cut(files_txt, 600),
                       600, "FILES section or the card's config records"))
    blocks.append(_blk("examples", "evidence", "feed", "doc:EXAMPLES", _cut(sec(sections, "EXAMPLES"), 1000), 1000,
                       "EXAMPLES section"))
    blocks.append(_blk("exit_status", "evidence", "feed", "doc:EXIT STATUS", _cut(sec(sections, "EXIT STATUS"), 400),
                       400, "EXIT STATUS section"))
    help_txt = _help_text(card, snap, prog, 1200) if thin else ""
    blocks.append(_blk("help_output", "evidence", "feed", "programs help capture", help_txt, 1200,
                       "only when the main block is thin (<200 words)", reason="main block not thin"))
    comp = _completion_for_program(con, fam, prog, 600)
    blocks.append(_blk("completion_spec", "named-items", "feed", "claims carapace/fig", comp, 600,
                       "completion descriptions of the program's options"))
    # on-demand (never fed)
    blocks.append(_blk("see_also", "pointers", "on-demand", "doc:SEE ALSO", _cut(sec(sections, "SEE ALSO"), 400), 400,
                       "never fed"))
    pm = card.get("program", {}).get("value") or {}
    meta = "; ".join(f"{k}: {pm.get(k)}" for k in ("owner", "version", "kind", "class") if pm.get(k))
    blocks.append(_blk("package_metadata", "metadata", "on-demand", "card.program + claims card_meta", _cut(meta, 300),
                       300, "never fed"))
    return {"kind": "card.description", "blocks": blocks, "meta": {"main_words": main_words, "thin": thin,
                                                                  "sections": [s["name"] for s in sections]}}


def _build_option(src: dict, con=None) -> dict:
    card, snap, prog, opt = src["card"], src["snap"], src["program"], src["record"]
    fam = src.get("family") or _family_of(snap)
    forms = [f.get("form") for f in (opt.get("forms") or []) if f.get("form")]
    opts = card.get("options", {}).get("value") or []
    idx = next((i for i, o in enumerate(opts) if o.get("id") == opt.get("id")), None)
    main_txt = src.get("main_text") or ""
    blocks = [_blk("option_span", "main", "feed", "doc:OPTIONS block", main_txt, 1400, "the option's quote span")]
    blocks.append(_blk("option_neighbours", "named-items", "feed", "card.options[] neighbours",
                       _card_option_neighbours(card, idx, 4) if idx is not None else "", 300, "neighbour tag lines"))
    blocks.append(_blk("help_span", "evidence", "feed", "help capture",
                       _help_option_line(card, snap, prog, forms, 400) if src.get("anchor_kind") == "man" else "", 400,
                       "help line when the anchor is a man span"))
    rel = []
    fs = set(forms)
    for r in ((card.get("env_vars") or {}).get("value") or []) + ((card.get("config_files") or {}).get("value") or []):
        ro = r.get("related_option")
        if ro and (ro in fs or any(ro.strip("-") == f.strip("-") for f in fs)):
            name = r.get("name") or r.get("path")
            rel.append(f"{name} (related option {ro})")
    blocks.append(_blk("related_env_files", "evidence", "feed", "card env/config records", _cut("\n".join(rel), 300),
                       300, "env/config records tied to the option"))
    blocks.append(_blk("completion_spec", "evidence", "feed", "claims carapace/fig",
                       _completion_for_option(con, fam, prog, forms, opt.get("label"), 300), 300,
                       "completion description / value domain of the option"))
    blocks.append(_blk("program", "aux", "on-demand", "card.program + synopsis", _prog_line(card, prog, fam), 160,
                       "never fed"))
    pm = card.get("program", {}).get("value") or {}
    blocks.append(_blk("package_metadata", "metadata", "on-demand", "card.program", _cut(
        "; ".join(f"{k}: {pm.get(k)}" for k in ("owner", "version") if pm.get(k)), 200), 200, "never fed"))
    return {"kind": "option.description", "blocks": blocks, "meta": {"forms": forms}}


def _build_field(kind: str, src: dict, con=None) -> dict:
    card, snap, prog, rec = src["card"], src["snap"], src["program"], src["record"]
    fam = src.get("family") or _family_of(snap)
    if kind == "env_var":
        main_id, name = "env_block", rec.get("name")
        coll = (card.get("env_vars") or {}).get("value") or []
        sib = [r.get("name") for r in coll if r.get("name") and r.get("name") != name]
        rel_opt_form = rec.get("related_option")
        others = [f"{r.get('name')} ({r.get('related_option')})" for r in coll
                  if r.get("name") != name and r.get("related_option")]
    else:
        main_id, name = "files_block", rec.get("path")
        coll = (card.get("config_files") or {}).get("value") or []
        sib = [r.get("path") for r in coll if r.get("path") and r.get("path") != name]
        rel_opt_form = rec.get("related_option")
        others = []
    blocks = [_blk(main_id, "main", "feed", "doc:ENVIRONMENT|FILES block", src.get("main_text") or "", 1000,
                   "NAME line + tag + paragraph")]
    blocks.append(_blk("program", "evidence", "feed", "doc:NAME / card.synopsis", _prog_line(card, prog, fam), 160,
                       "the page's NAME line"))
    # related option: option whose description names the path / the declared related_option
    ro_txt = ""
    opts = card.get("options", {}).get("value") or []
    want = (rel_opt_form or "").strip()
    base = os.path.basename((name or "").rstrip("/")) if kind == "config_path" else None
    cand = None
    if want:
        cand = next((o for o in opts if any(f.get("form") == want for f in (o.get("forms") or []))), None)
    if cand is None and base and len(base) >= 4:
        cand = next((o for o in opts if base in (o.get("description") or "")), None)
    if cand is not None:
        forms = [f.get("form") for f in (cand.get("forms") or []) if f.get("form")]
        ro_txt = f"{', '.join(forms)}: {(cand.get('description') or '').strip()}"
    blocks.append(_blk("related_option", "evidence", "feed", "card.options[]", _cut(ro_txt, 500), 500,
                       "the option that names the record", reason="no related option found"))
    blocks.append(_blk("siblings", "named-items", "feed", "card records", _cut("\n".join(str(x) for x in sib[:6]), 200),
                       200, "other records of the same card (names only)"))
    if kind == "config_path":
        envs = (card.get("env_vars") or {}).get("value") or []
        et = "\n".join(f"{r.get('name')}: {(r.get('description') or '')[:120]}" for r in envs
                       if base and base in ((r.get("description") or "") + " " + (r.get("related_option") or "")))
        blocks.append(_blk("environment", "evidence", "feed", "card.env_vars[]", _cut(et, 300), 300,
                           "env record naming the path"))
    else:
        cf = (card.get("config_files") or {}).get("value") or []
        ft = "\n".join(f"{r.get('path')}" for r in cf if name and name in ((r.get("description") or "") + " " + (r.get("related_option") or "")))
        blocks.append(_blk("files", "evidence", "feed", "card.config_files[]", _cut(ft, 300), 300,
                           "config record naming the variable"))
    blocks.append(_blk("package_metadata", "metadata", "on-demand", "card.program", _cut(
        "; ".join(f"{k}: {v}" for k, v in (card.get("program", {}).get("value") or {}).items()
                  if k in ("owner", "version") and v), 200), 200, "never fed"))
    return {"kind": kind, "blocks": blocks, "meta": {}}


ENUMERATOR_CARD = {"sysctl": "sysctl", "defaults": "defaults", "kconfig": None, "nix": "nix-env",
                   "udev": "udevadm", "kernel": None}


def _build_knob(src: dict, con=None) -> dict:
    f = src["fields"]
    blocks = [_blk("knob_record", "main", "feed", "claims has_description/type/default/summary",
                   src.get("main_text") or "", 1200, "T7 description and declared lines")]
    subj = "knob:" + (f.get("knob") or "")
    rows = _claims_rows(con, "select predicate, file, offset, length from claims where subject = ? and "
                             "predicate in ('has_field','has_example','has_summary')", (subj,))
    spec, ex = [], ""
    for r in rows:
        v = r["value"]
        if r["predicate"] == "has_field":
            if isinstance(v, dict):
                if v.get("field") == "kconfig_record":
                    spec.append(f"prompt: {v.get('prompt')}")
                    if v.get("defaults"):
                        spec.append("defaults: " + json.dumps(v.get("defaults"))[:80])
                elif v.get("field") == "sysctl_record":
                    spec.append(f"namespace: {v.get('namespace')}; documented: {v.get('documented')}; "
                                f"doc_path: {v.get('doc_path')}")
                else:
                    spec.append("; ".join(f"{k}: {str(x)[:80]}" for k, x in v.items() if k != "field")[:240])
        elif r["predicate"] == "has_example":
            ex = v if isinstance(v, str) else json.dumps(v)
    blocks.append(_blk("knob_spec", "evidence", "feed", "claims has_field", _cut("\n".join(spec), 400), 400,
                       "has_field record (long dependency expressions dropped)"))
    blocks.append(_blk("knob_example", "evidence", "feed", "claims has_example", _cut(ex, 300), 300, "example claim"))
    # enumerator: the T2 card of the tool that reads/sets the knob
    enum_txt = ""
    ename = ENUMERATOR_CARD.get((f.get("knob_kind") or "").lower())
    if ename:
        snap = src.get("snap") or _default_snap()
        cp = os.path.join(REPO, "data", "cards", snap, ename, "card.json") if snap else ""
        if cp and os.path.exists(cp):
            c = json.load(open(cp))
            lines = []
            for o in (c.get("options", {}).get("value") or [])[:12]:
                forms = ", ".join(x.get("form", "") for x in (o.get("forms") or []) if x.get("form"))
                lines.append(f"{forms}  {o.get('label') or ''}".rstrip())
            enum_txt = "\n".join(lines)
    blocks.append(_blk("enumerator", "named-items", "feed", "T2 enumerator card options[]", _cut(enum_txt, 300), 300,
                       "options of the enumerator tool"))
    return {"kind": "system_knob", "blocks": blocks, "meta": {"subject": subj}}


def _build_generic(kind: str, src: dict, con=None) -> dict:
    spec = plan_spec(kind)
    m = spec["main"]
    blocks = [_blk(m["id"], "main", "feed", m["source"], src.get("main_text") or "", m["budget"], m["rule"])]
    return {"kind": kind, "blocks": blocks, "meta": {}}


# --------------------------------------------------------------------------- public API
def build(kind: str, src: dict, con=None) -> dict:
    """Build the context plan instance for one subject. `src` carries the card + record + main text.

    Returns {"kind", "plan_id", "blocks": [block...], "meta"}. Every block carries text, chars,
    sha256, included (non-empty and within rule), feed and role.
    """
    if kind == "card.description":
        p = _build_card(src, con)
    elif kind == "option.description":
        p = _build_option(src, con)
    elif kind in ("env_var", "config_path"):
        p = _build_field(kind, src, con)
    elif kind == "system_knob":
        p = _build_knob(src, con)
    else:
        p = _build_generic(kind, src, con)
    spec = plan_spec(kind)
    # enforce budgets (a builder never exceeds its block budget)
    for b, s in zip(p["blocks"], [spec["main"]] + list(spec["additional"])):
        if b["chars"] > b["budget"]:
            b["text"] = _cut(b["text"], b["budget"])
            b["chars"] = len(b["text"])
            b["sha256"] = _sha(b["text"])
    p["plan_id"] = plan_id(kind)
    p["main"] = next(b for b in p["blocks"] if b["role"] == "main")
    p["additional"] = [b for b in p["blocks"] if b["role"] != "main"]
    p["fed_chars"] = sum(b["chars"] for b in p["blocks"] if b["included"] and b["feed"] == "feed")
    p["aux_chars"] = sum(b["chars"] for b in p["blocks"] if b["included"] and b["feed"] == "on-demand")
    return p


def fed_blocks(p: dict) -> list[dict]:
    return [b for b in p["blocks"] if b["included"] and b["feed"] == "feed"]


def assemble(p: dict, include=None, only=None) -> str:
    """The prompt-side rendering of the plan: labelled blocks, main first.

    include: roles to render (default: the fed roles). only: explicit block ids (runtime dispatch).
    """
    include = tuple(include) if include is not None else FEED_ROLES
    out = []
    for b in p["blocks"]:
        if not b["included"] or not b["text"]:
            continue
        if only is not None:
            if b["id"] not in only:
                continue
        elif b["role"] not in include:
            continue
        out.append(f"=== {b['id']} [{b['role']}] ===\n{b['text']}")
    return "\n\n".join(out)


def evidence_text(p: dict) -> str:
    """The gate's support anchor: every fed block (main + evidence + named-items), in plan order."""
    return "\n\n".join(b["text"] for b in fed_blocks(p) if b["text"])


# ---- produce-side feed policy (2-R71 holdout verdict, protocol 26 §16 / report §3)
# "plan"      the fed blocks of the plan (main + evidence + named-items)
# "main-only" the plan declares its blocks but only the main block is fed (the 2-R69 anchor feed)
# "flat"      not a plan feed: the kind keeps its pre-plan feed (12k window for card.description)
FEED_POLICY = {"card.description": "flat", "option.description": "plan", "env_var": "plan",
               "config_path": "main-only", "system_knob": "main-only"}


def fed_for_produce(p: dict) -> list[dict]:
    if FEED_POLICY.get(p["kind"], "plan") == "main-only":
        return [b for b in p["blocks"] if b["role"] == "main" and b["included"]]
    return fed_blocks(p)


def assemble_for_produce(p: dict) -> str:
    """The prompt-side context a produce path feeds under the 2-R71 policy."""
    bs = fed_for_produce(p)
    return "\n\n".join(f"=== {b['id']} [{b['role']}] ===\n{b['text']}" for b in bs if b["text"])


def evidence_for_produce(p: dict) -> str:
    """The support anchor a produce path gates against under the 2-R71 policy."""
    return "\n\n".join(b["text"] for b in fed_for_produce(p) if b["text"])


def context_record(p: dict) -> dict:
    """The asset-side record of the plan: ids, roles, sources, budgets, chars, sha256 — never the text."""
    def one(b):
        return {"id": b["id"], "role": b["role"], "feed": b["feed"], "source": b["source"],
                "budget": b["budget"], "chars": b["chars"], "sha256": b["sha256"],
                "included": b["included"], **({"reason": b["reason"]} if b.get("reason") else {})}
    fed = fed_blocks(p)
    return {"plan_id": p["plan_id"], "version": PLAN_VERSION,
            "main": one(p["main"]), "additional": [one(b) for b in p["additional"]],
            "n_fed": len(fed), "fed_chars": p["fed_chars"], "aux_chars": p["aux_chars"],
            "evidence_sha256": _sha(evidence_text(p))}


def dispatch(kind: str, src: dict, want: list[str] | None = None, con=None) -> str:
    """Runtime dispatch: assemble the main block plus the requested auxiliary blocks (§4d)."""
    p = build(kind, src, con)
    ids = [b["id"] for b in p["blocks"] if b["included"]]
    if want is None:
        return assemble(p, include=("main", "evidence", "named-items"))
    keep = [p["main"]["id"]] + [w for w in want if w in ids]
    return assemble(p, only=keep)


def connect() -> sqlite3.Connection | None:
    p = os.path.join(REPO, "data", "claims", "claims.db")
    if not os.path.exists(p):
        return None
    try:
        return sqlite3.connect(f"file:{p}?mode=ro", uri=True)
    except Exception:
        return None


if __name__ == "__main__":
    import sys
    k = sys.argv[1] if len(sys.argv) > 1 else "card.description"
    print(json.dumps({kk: vv for kk, vv in plan_spec(k).items()}, indent=1))
