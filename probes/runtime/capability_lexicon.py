#!/usr/bin/env python3
"""Capability paraphrase lexicon builder (2-R80) — deterministic, no model.

Reads the T7 `intent_example` claims (nl2bash, tldr, cheat-sheets, navi-cheats, unixman), maps
each example's command to a capability id by the command's program (and subcommand token), and
keeps the natural-language (NL) phrasing as paraphrase evidence for that capability.

  python3 probes/runtime/capability_lexicon.py [--write] [--stats]

Determinism: the claim files are read in fixed source order, examples are deduplicated by
normalised token key, phrases are sorted, and nothing depends on dict/hash order.  The result is
`probes/runtime/capability_lexicon.json`:

  capabilities: {capability id: {phrases: [{text, source, program, command, count}], tokens: {tok: n}}}

Evidence rules (documented in the report, 2-R80 §2):
  1. program = qualifiers.program, else the first token of the command after env assignments and
     sudo/env wrappers (basename, so /bin/grep -> grep).
  2. candidates = capabilities whose census/curated members / program index include the program.
  3. subcommand token (second token, not a flag/placeholder) narrows the candidates when a
     candidate's member record for that program carries the token.
  4. a program that is the curated canonical or a curated member of exactly one capability names
     that capability (protocol 31 bridge is the intent layer).
  5. otherwise one candidate, or the candidate whose document is closest to the NL phrase (idf
     overlap) with a margin; ties are dropped as ambiguous (counted in the stats).
  6. a phrasing is kept when >= 2 of its content tokens name the capability (its document =
     definition + id tokens + curated names + cue phrases), after normalisation, dedupe and a
     per-capability cap.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import capability as C  # noqa: E402

SOURCES = ["tldr", "navi-cheats", "cheat-sheets", "unixman", "nl2bash"]
RELEASE = "2026-12-26"
OUT = os.path.join(HERE, "capability_lexicon.json")
MAX_PHRASES = 40
MAX_TOKENS = 200
MAX_PHRASE_CHARS = 140

WRAPPERS = {"sudo", "doas", "env", "command", "exec", "nice", "nohup", "time", "builtin", "stdbuf"}
# 2-R80: only code-shaped characters reject a phrase; globs, paths and quotes are normal in NL and
# are folded to spaces by norm_phrase ("Add "A new line" on top of each *.py files").
BAD_CHARS = set("{}<>\\`|;&$[]")
PLACEHOLDER = re.compile(r"\{\{|\$\{|\$\(")


def parse_head(command):
    """(program, subcommand) from a shell command string, or (None, None)."""
    if not command:
        return None, None
    cmd = command.strip()
    if not cmd or cmd[0] in "([!#" or cmd.startswith(("http://", "https://")):
        return None, None
    # split on shell separators: the first simple command is the head
    first = re.split(r"\|\||&&|\||;", cmd)[0].strip()
    parts = first.split()
    i = 0
    while i < len(parts):
        t = parts[i]
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", t):           # env assignment
            i += 1
            continue
        if t in WRAPPERS:
            i += 1
            continue
        if t.startswith("-"):
            i += 1
            continue
        break
    if i >= len(parts):
        return None, None
    head = os.path.basename(parts[i].strip("'\""))
    if not re.match(r"^[A-Za-z0-9_][A-Za-z0-9_.+-]*$", head):
        return None, None
    sub = None
    if i + 1 < len(parts):
        t = parts[i + 1].strip("'\"")
        if re.match(r"^[a-z][a-z0-9_-]+$", t) and t not in C.STOP:
            sub = t
    return head, sub


def norm_phrase(text):
    s = str(text or "").strip()
    if not s:
        return None
    s = re.sub(r"^\s*(to|for)\s+", "", s, flags=re.I)
    s = s.strip().strip("-–—:;,.").strip()
    if len(s) < 6 or len(s) > MAX_PHRASE_CHARS:
        return None
    if any(ch in BAD_CHARS for ch in s):
        return None
    if PLACEHOLDER.search(s):
        return None
    s = s.lower()
    s = re.sub(r"[*/\\\"'`_]+", " ", s)
    s = re.sub(r"[^a-z0-9 ,.'-]+", " ", s)
    s = " ".join(s.split())
    if len(s.split()) < 3:
        return None
    if len(s) < 6:
        return None
    return s


def iter_claims(src):
    path = os.path.join(C.REPO, "data", "claims", src, RELEASE + ".jsonl")
    if not os.path.exists(path):
        return
    with open(path) as fh:
        for line in fh:
            line = line.strip()
            if not line or '"intent_example"' not in line:
                continue
            try:
                rec = json.loads(line)
            except Exception:
                continue
            if rec.get("predicate") != "intent_example" or rec.get("status") != "active":
                continue
            yield rec


class Builder:
    def __init__(self):
        self.idx = C.CapabilityIndex(use_lexicon=False)
        self.stats = Counter()
        self.per_source = defaultdict(Counter)
        self.phrases = defaultdict(dict)        # cid -> {key: {text, source, program, command, count}}
        self.ambiguous = Counter()
        self.dropped_curate = []
        self.curated_by_tool = defaultdict(set)
        for brid, c in self.idx.bridges.items():
            target = self.idx.alias.get(brid, brid)
            for nm in [c.get("canonical")] + [m.get("name") for m in (c.get("members") or [])]:
                if nm:
                    self.curated_by_tool[nm].add(target)
        self.id_to_doc = {cid: set(rec_doc) for cid, rec_doc in self.idx.docs.items()}

    def naming_tokens(self, cid):
        rec = self.idx.caps[cid]
        toks = set(self.idx.docs.get(cid) or ())
        for ph in C.CUES.get(cid, []) + C.CUES.get("capability:" + cid.split(":", 1)[-1], []):
            toks |= set(C.tokens(ph))
        for nm in (rec.get("curated_names") or {}).values():
            toks |= set(C.tokens(nm))
        # 2-R80: the verb synonyms and object synonyms of the record count as naming the capability
        # (memory-usage: "display amount of free memory" names `display` + `memory`)
        for f in C.VERB_SYN.get(rec.get("verb") or "", []) + C.OBJ_SYN.get(rec.get("object") or "", []):
            toks |= set(C.tokens(f))
        return toks

    def nl_scores(self, pool, nl):
        qt = set(C.tokens(nl))
        if not qt:
            return []
        scored = []
        for cid in pool:
            inter = qt & self.id_to_doc.get(cid, set())
            scored.append((sum(self.idx.idf.get(t, self.idx.idf_default) for t in inter), cid))
        scored.sort(reverse=True)
        return scored

    def resolve(self, program, sub, nl, source):
        cands = sorted(c for c in self.idx.program_index.get(program, ()) if c in self.idx.caps)
        if not cands:
            self.stats["no_candidate"] += 1
            self.per_source[source]["no_candidate"] += 1
            return None
        pool = cands
        cid, rule = None, None
        if sub:
            subhits = []
            for cid_ in cands:
                for m in self.idx.caps[cid_]["members"]:
                    mname = m.get("tool") or m.get("program")
                    if mname != program:
                        continue
                    toks = list(m.get("tokens") or [])
                    if m.get("token"):
                        toks.append(m.get("token"))
                    if sub in toks:
                        subhits.append(cid_)
                        break
            if len(subhits) == 1:
                cid, rule = subhits[0], "by_subcommand"
            elif subhits:
                pool = sorted(set(subhits))
        if not cid and len(pool) == 1:
            cid, rule = pool[0], "single_candidate"
        if not cid:
            cur = sorted(self.curated_by_tool.get(program, set()) & set(pool))
            if len(cur) == 1:
                cid, rule = cur[0], "by_curated_bridge"
            elif cur:
                pool = cur
        if not cid:
            # score the remaining candidates by idf overlap between the NL phrase and the record
            scored = self.nl_scores(pool, nl)
            if not scored or scored[0][0] <= 0:
                self.ambiguous[program] += 1
                self.stats["ambiguous"] += 1
                return None
            if len(scored) > 1 and scored[0][0] < 1.5 * scored[1][0]:
                self.ambiguous[program] += 1
                self.stats["ambiguous"] += 1
                return None
            cid, rule = scored[0][1], "by_nl_overlap"
        else:
            # 2-R80: the phrasing itself must not contradict the program-level choice — if another
            # candidate names the phrasing clearly better (1.25x and a margin), it wins.
            scored = self.nl_scores(cands, nl)
            if scored and scored[0][1] != cid and scored[0][0] > 0:
                chosen = next((s for s, c in scored if c == cid), 0.0)
                second = scored[1][0] if len(scored) > 1 else 0.0
                if scored[0][0] >= 1.25 * max(chosen, 1e-9) and scored[0][0] >= 1.25 * second:
                    cid, rule = scored[0][1], rule + "+nl_override"
        self.stats[rule] += 1
        return cid

    def run(self):
        for source in SOURCES:
            for rec in iter_claims(source):
                self.stats["claims"] += 1
                self.per_source[source]["claims"] += 1
                q = rec.get("qualifiers") or {}
                nl = rec.get("value")
                cmd = q.get("command") or ""
                program = q.get("program")
                sub = None
                if not program:
                    program, sub = parse_head(cmd)
                else:
                    program = os.path.basename(str(program).strip())
                    _, sub = parse_head(cmd)
                    if sub == program:
                        sub = None
                if not program:
                    self.stats["no_program"] += 1
                    self.per_source[source]["no_program"] += 1
                    continue
                cid = self.resolve(program, sub, nl, source)
                if not cid:
                    self.per_source[source]["unresolved"] += 1
                    continue
                self.per_source[source]["resolved"] += 1
                phrase = norm_phrase(nl)
                if not phrase:
                    self.stats["malformed_nl"] += 1
                    continue
                ctoks = set(C.tokens(phrase))
                if len(ctoks & self.naming_tokens(cid)) < 2:
                    self.stats["not_naming"] += 1
                    self.per_source[source]["not_naming"] += 1
                    self.dropped_curate.append((cid, phrase))
                    continue
                key = " ".join(sorted(ctoks))
                slot = self.phrases[cid]
                if key in slot:
                    slot[key]["count"] += 1
                    continue
                slot[key] = {"text": phrase, "source": source, "program": program,
                             "command": cmd[:160], "count": 1}
                self.stats["kept"] += 1
                self.per_source[source]["kept"] += 1

    def output(self):
        caps = {}
        for cid in sorted(self.phrases):
            items = sorted(self.phrases[cid].values(),
                           key=lambda p: (-p["count"], SOURCES.index(p["source"]), p["text"]))[:MAX_PHRASES]
            tokc = Counter()
            for p in items:
                for t in C.tokens(p["text"]):
                    tokc[t] += 1
            caps[cid] = {"n_phrases": len(items), "phrases": items,
                         "tokens": dict(sorted(tokc.items(), key=lambda kv: (-kv[1], kv[0]))[:MAX_TOKENS])}
        return {
            "schema": "capability-lexicon/1", "round": "2-R80", "protocol": "34 §13 (query layer)",
            "built_from": {"claims_db": "data/claims/claims.db", "release": RELEASE,
                           "predicate": "intent_example", "sources": SOURCES,
                           "builder": "probes/runtime/capability_lexicon.py"},
            "rules": ["program = qualifiers.program else the command head (after env/ sudo wrappers)",
                      "candidates = program index over the five built landscapes + curated 89",
                      "subcommand token narrows candidates by the member record's tokens",
                      "curated bridge canonical/member names the capability (unique -> chosen)",
                      "ties: idf overlap of the NL phrase with the record document, 1.5x margin else drop",
                      "phrasing kept when >= 2 content tokens name the capability; deduped; capped 40"],
            "counts": {"claims": self.stats["claims"], "kept": self.stats["kept"],
                       "capabilities": len(caps),
                       "by_rule": {k: v for k, v in sorted(self.stats.items())
                                   if k not in ("claims", "kept")},
                       "per_source": {s: dict(self.per_source[s]) for s in SOURCES},
                       "top_ambiguous_programs": self.ambiguous.most_common(25)},
            "capabilities": caps,
        }


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--stats", action="store_true")
    a = ap.parse_args(argv)
    t0 = time.time()
    b = Builder()
    b.run()
    out = b.output()
    out["seconds"] = round(time.time() - t0, 1)
    print(json.dumps(out["counts"], indent=1))
    print("capabilities with phrases:", len(out["capabilities"]),
          "| phrases:", sum(v["n_phrases"] for v in out["capabilities"].values()),
          "| seconds:", out["seconds"])
    if a.stats:
        for cid in sorted(out["capabilities"]):
            v = out["capabilities"][cid]
            print(f"-- {cid} ({v['n_phrases']})")
            for p in v["phrases"][:6]:
                print("     ", p["source"], "|", p["text"])
    if a.write:
        with open(OUT, "w") as fh:
            json.dump(out, fh, indent=1)
        print("wrote", OUT, os.path.getsize(OUT) // 1024, "KB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
