#!/usr/bin/env python3
"""Step R (2-R38): deterministic training-data generator for the runtime LoRA.

Generates (host, intent, retrieved candidate cards, host line, session line) -> gold
{program, operation, args} | {error: unavailable, reason} pairs from the F1 graph
(data/graph/graph.db + cards), in the *same* prompt format as probes/runtime/runtime_eval.py.

Classes (weights):
  option            a behaviour label of a retrieved program (operation selection)
  value             a behaviour label with a value slot (args.value), sometimes files/pattern
  simple            plain request -> program default behaviour (operation null)
  hostsplit         operation exists in the graph but not on this host -> unavailable
  hostsplit_value   same, for a value-carrying label
  permission        session profile is read-only and the only program needs fs-write -> unavailable
  refuse            vague request -> ambiguous, unavailable
  history           two-turn: prior gold turn + a follow-up that switches the operation

Hard negatives: candidates come from the real bge-small retriever (k=5, m=5 shown labels);
for an ok row the gold program is force-inserted when retrieval missed it, and the gold label
is stripped from every distractor's shown labels, so exactly one candidate admits the operation.

Window: prompts are built with shorter card excerpts than the eval (fewer shown labels, cut
descriptions) so prompt+answer fits the memory-bound training sequence; at eval the baseline
prompt (k=5, m=14, full descriptions) is used unchanged.  This mismatch is measured and reported.

Usage:
  python3 probes/runtime-adapter/gen_data.py            # -> data/adapt-rt/{train,valid}.jsonl
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "runtime"))
import runtime_eval as R  # noqa: E402
from retrieve import RuntimeIndex  # noqa: E402

OUT_DIR = os.path.join(REPO, "data", "adapt-rt")
BIN = os.path.join(REPO, "probes", "engine-matrix", "target", "release", "engine-matrix")
SCRATCH = os.path.join(REPO, "data", "adapt-rt", "_tok")

HOST_KEYS = ["macos-27.3", "ubuntu-26.04", "alpine-3.24", "fedora-45"]
HOST_W = {"macos-27.3": 0.30, "ubuntu-26.04": 0.28, "alpine-3.24": 0.24, "fedora-45": 0.18}
SEED = 20261238

FULL_SESSION = ("read and write inside the working directory, stdout; no network, no privilege "
                "escalation.")
RO_SESSION = ("read-only inside the working directory, stdout; no file writes, no network, no "
              "privilege escalation.")

EXCLUDE_LABELS = {"print-help", "print-version"}
NUM_POOL = ["1", "2", "3", "5", "10", "20", "30", "50", "100", "200", "500"]
FILE_POOL = ["access.log", "notes.txt", "report.txt", "data.txt", "data.csv", "config.yaml",
             "app.log", "README.md", "archive.tar", "src", "docs", "essay.txt", "summary.txt",
             "out.txt", "input.txt", "project"]
PAT_POOL = ["error", "TODO", "^#", "[0-9]+", "foo", "warn", "ERROR"]

# shown-label caps (shorter than eval's M=14 -> the window mismatch recorded in 2-R38)
M_TRAIN = 5
K_TRAIN = 5

T_OPTION = [
    "use the {hl} option of {prog}",
    "run {prog} with {form}",
    "{prog}: turn on {hl}",
    "I need {prog} in {hl} mode",
    "enable {hl} for {prog}",
    "{prog} with {hl}",
    "pass {form} to {prog}",
    "make {prog} use {hl}",
    "show the {hl} output of {prog} on {file}",
    "apply {hl} when running {prog} on {file}",
    "use {prog} with {hl} to search for the pattern {pat}",
    "run {prog} with {form} and show lines matching {pat}",
]
T_VALUE = [
    "run {prog} with {hl} set to {val}",
    "{prog} {hl} {val}",
    "use {hl} {val} with {prog}",
    "set the {hl} to {val} for {prog}",
    "pass {val} to the {hl} option of {prog}",
    "use {val} as the {hl} for {prog}",
    "{prog} with {form} {val} on {file}",
    "I want {hl} {val} from {prog}",
    "run {prog} on {file} with {hl}={val}",
    "use {prog} with {hl} {val} for {file}",
    "{prog} {hl} {val} on {file}",
]
T_SIMPLE = [
    "run {prog} on {file}",
    "use {prog} on {file}",
    "show me the output of {prog} for {file}",
    "run {prog}",
    "use {prog} in the current directory",
    "I need to {syn}",
    "please {syn}",
    "{syn}",
    "help me {syn}",
    "I want to {syn} for {file}",
]
T_REFUSE = [
    "do something useful with the files in this directory",
    "make the system faster",
    "handle the thing I asked about earlier",
    "fix it",
    "clean this up",
    "sort it out",
    "process the data properly",
    "do the needful",
    "make it better",
    "help me with the files",
    "can you handle this for me",
    "optimize everything",
    "deal with the output somehow",
    "just make it work",
]
T_HISTORY = [
    "now do it {hl} instead",
    "now also enable {hl}",
    "now show it {hl}",
    "make it {hl} instead",
    "now switch to {hl}",
    "and now in {hl} mode",
    "now use {hl} as well",
]


def fmt_forms(forms):
    return ", ".join(forms)


def humanize(label):
    return label.replace("-", " ")


def card_block(c, effects, syn_max=140, desc_max=240, lab_desc_max=150):
    lines = [f"### {c['program']} — {c['synopsis'][:syn_max]}"]
    if effects:
        lines.append(f"effects: {', '.join(effects)}")
    desc = c["description"][:desc_max]
    if desc:
        lines.append(f"description: {desc}")
    lines.append("operations:")
    for l in c["labels"]:
        arg = ""
        if l["arity"] == "one":
            v = l["value"] or {}
            arg = f" <{v.get('name') or 'value'}>"
        elif l["arity"] == "optional":
            arg = " [<value>]"
        d = (l.get("description") or "")[:lab_desc_max]
        lines.append(f"- {l['label']}{arg} [{fmt_forms(l['forms'])}]: {d}")
    return "\n".join(lines)


class Gen:
    def __init__(self, idx: RuntimeIndex, rng: random.Random):
        self.idx = idx
        self.rng = rng
        self.eff = {}
        for prog, fam, cap in idx.con.execute(
                "SELECT p.program, p.family, e.label FROM nodes p JOIN edges e ON e.src=p.id "
                "WHERE p.type='program' AND e.type='requires'"):
            self.eff.setdefault((fam, prog), set()).add(cap)
        self.eff = {k: sorted(v) for k, v in self.eff.items()}
        self.fswrite_pairs = sorted({(k[0], k[1]) for k, v in self.eff.items() if "fs-write" in v})
        self.hosts_labs = idx.labels  # (host, prog) -> {label: info}
        self.progs = sorted({p for (h, p) in idx.labels if h == HOST_KEYS[0]})
        # positive pool: (host, prog, label) with a real (non-placeholder) label on that host
        self.pos = {}
        self.pos_val = {}
        for h in HOST_KEYS:
            for p in self.progs:
                for lab, info in idx.labels.get((h, p), {}).items():
                    if lab.startswith("short-") or lab in EXCLUDE_LABELS:
                        continue
                    self.pos.setdefault(h, []).append((p, lab))
                    if info.get("arity") in ("one", "optional"):
                        self.pos_val.setdefault(h, []).append((p, lab))
        # hostsplit pool: real label of prog that exists on another host but not this one; also
        # skip when any of that label's forms is already present on this host under another label
        # (otherwise "run sed with -c" would be admitted by a different label on the host)
        self.split = {}
        self.split_val = {}
        for h in HOST_KEYS:
            for p in self.progs:
                here = idx.labels.get((h, p), {})
                here_labels = set(here)
                here_forms = {f for info in here.values() for f in info.get("forms", [])}
                for h2 in HOST_KEYS:
                    if h2 == h:
                        continue
                    for lab, info in idx.labels.get((h2, p), {}).items():
                        if lab.startswith("short-") or lab in EXCLUDE_LABELS or lab in here_labels:
                            continue
                        if any(f in here_forms for f in info.get("forms", [])):
                            continue
                        self.split.setdefault(h, []).append((p, lab, h2))
                        if info.get("arity") in ("one", "optional"):
                            self.split_val.setdefault(h, []).append((p, lab, h2))
        # dedupe pools
        for d in (self.pos, self.pos_val, self.split, self.split_val):
            for h in list(d):
                d[h] = sorted(set(d[h]))

    # ---------------------------------------------------------------- candidates
    def _lab_entry(self, host, prog, label):
        info = self.idx.labels[(host, prog)][label]
        return {"label": label, "forms": info["forms"], "arity": info["arity"],
                "setting": info.get("setting"), "description": info.get("description") or "",
                "value": info.get("value"), "label_basis": info.get("label_basis"),
                "confidence": info.get("confidence")}

    def _card(self, host, prog, labels, m):
        all_labs = self.idx.labels.get((host, prog), {})
        c = self.idx.cards.get((host, prog), {})
        return {"program": prog, "score": 1.0, "labels": [self._lab_entry(host, prog, l) for l in labels],
                "n_labels_total": len(all_labs), "truncated": len(all_labs) > len(labels),
                "synopsis": c.get("synopsis", ""), "description": c.get("description", "")}

    def _fix_distractor_labels(self, host, prog, labels, ban, m, want_m=None):
        """drop `ban` (set of labels) from a distractor's shown labels, top up from its pool"""
        want_m = want_m or m
        all_labs = self.idx.labels.get((host, prog), {})
        keep = [l for l in labels if l not in ban]
        if len(keep) > want_m:
            keep = keep[:want_m]
        if len(keep) < want_m:
            rest = [l for l in all_labs if l not in ban and l not in keep]
            self.rng.shuffle(rest)
            keep += rest[: want_m - len(keep)]
        return keep

    def _retrieve(self, host, query, k=K_TRAIN, m=M_TRAIN):
        res = self.idx.retrieve(host, query, k=k, m_labels=m, label_lex_boost=0.08)
        cands = [{"program": c["program"], "score": c["score"],
                  "labels": [dict(l, label=l["label"]) for l in c["labels"]],
                  "n_labels_total": c["n_labels_total"], "truncated": c["truncated"],
                  "synopsis": c.get("synopsis", ""), "description": c.get("description", "")}
                 for c in res["candidates"]]
        return cands

    def _labels_only(self, cands):
        return [{"program": c["program"], "labels": [l["label"] for l in c["labels"]]} for c in cands]

    def cands_ok(self, host, query, gold_prog, gold_label=None):
        """k candidates, gold program present; gold_label (if given) listed on the gold card and
        stripped from every distractor, so exactly one candidate admits the operation."""
        m, k = M_TRAIN, K_TRAIN
        ban = {gold_label} if gold_label else set()
        raw = self._retrieve(host, query)
        others = [c for c in raw if c["program"] != gold_prog]
        # distractors: strip the gold label from what they show
        distr = []
        for c in others[: k - 1]:
            labs = self._fix_distractor_labels(host, c["program"], [l["label"] for l in c["labels"]],
                                               ban, m)
            distr.append(self._card(host, c["program"], labs, m))
        # top up distractors from other programs on this host (deterministic)
        if len(distr) < k - 1:
            have = {d["program"] for d in distr} | {gold_prog}
            pool = [p for p in self.progs if p not in have and self.idx.labels.get((host, p))]
            self.rng.shuffle(pool)
            for p in pool:
                if len(distr) >= k - 1:
                    break
                all_labs = [l for l in self.idx.labels[(host, p)] if l not in ban]
                if not all_labs:
                    continue
                self.rng.shuffle(all_labs)
                distr.append(self._card(host, p, all_labs[:m], m))
        # gold card: gold label (if any) + m-1 random other labels, random shown position
        all_gold = self.idx.labels.get((host, gold_prog), {})
        other_labs = [l for l in all_gold if l not in ban]
        self.rng.shuffle(other_labs)
        glabs = ([gold_label] if gold_label else []) + other_labs[: m - 1 if gold_label else m]
        self.rng.shuffle(glabs)
        gold_card = self._card(host, gold_prog, glabs, m)
        pos = self.rng.randrange(len(distr) + 1)
        cands = distr[:pos] + [gold_card] + distr[pos:]
        return cands

    def cands_error(self, host, query, ban_label=None, force_prog=None):
        """k candidates; if ban_label, no candidate lists it; force_prog is guaranteed present."""
        m, k = M_TRAIN, K_TRAIN
        raw = self._retrieve(host, query)
        out, seen = [], set()
        for c in raw:
            if c["program"] in seen:
                continue
            seen.add(c["program"])
            ban = {ban_label} if ban_label else set()
            labs = self._fix_distractor_labels(host, c["program"], [l["label"] for l in c["labels"]],
                                               ban, m)
            out.append(self._card(host, c["program"], labs, m))
        if force_prog and force_prog not in seen:
            ban = {ban_label} if ban_label else set()
            all_labs = [l for l in self.idx.labels.get((host, force_prog), {}) if l not in ban]
            self.rng.shuffle(all_labs)
            card = self._card(host, force_prog, all_labs[:m], m)
            if out:
                out[-1] = card
            else:
                out.append(card)
        return out[:k]

    # ---------------------------------------------------------------- intents
    def pick_value(self, label, info):
        v = info.get("value") or {}
        kind, name = v.get("kind"), (v.get("name") or "").lower()
        ev = [x for x in (v.get("enum_values") or []) if re.fullmatch(r"[A-Za-z0-9._@+-]+", x)]
        if ev:
            return self.rng.choice(ev)
        if label in ("field-separator", "delimiter", "separator", "tag-separator"):
            return self.rng.choice([",", ":", "|", ";"])
        if kind == "number" or any(t in name for t in ("num", "count", "line", "width", "size",
                                                       "context", "max", "skip", "strip", "length",
                                                       "depth", "jobs", "bytes", "block")):
            return self.rng.choice(NUM_POOL)
        if any(t in name for t in ("delim", "separ")):
            return self.rng.choice([",", ":", "|", ";"])
        if kind in ("file", "path", "dir"):
            return self.rng.choice(FILE_POOL[:8])
        if kind == "regexp" or "pattern" in label or "regexp" in label:
            return self.rng.choice(PAT_POOL)
        if kind == "time":
            return self.rng.choice(["5s", "30s", "1m", "2h"])
        if kind == "port":
            return "8080"
        if kind == "device":
            return "ttyS0"
        if "suffix" in label or "suffix" in name:
            return self.rng.choice([".bak", ".old", ".tmp"])
        if "prefix" in label or "prefix" in name:
            return self.rng.choice(["pre_", "tmp_"])
        if "format" in label or "format" in name:
            return self.rng.choice(["json", "text", "plain"])
        if kind == "enum":
            return self.rng.choice(["auto", "always", "never"])
        return self.rng.choice(["alpha", "beta", "foo", "bar", "utf-8", "C", "3"])

    def pick_file(self):
        return self.rng.choice(FILE_POOL)

    def _form(self, info):
        forms = info["forms"]
        return self.rng.choice(forms) if forms else "--" + "value"

    def _syn(self, host, prog, max_chars=70):
        syn = (self.idx.cards.get((host, prog), {}).get("synopsis") or "").strip()
        syn = syn.rstrip(".").strip()
        if not syn:
            return ""
        syn = re.sub(r"\s+", " ", syn)
        if len(syn) > max_chars:
            syn = syn[:max_chars].rsplit(" ", 1)[0]
        return syn[0].lower() + syn[1:] if len(syn) > 1 else syn.replace(syn, syn.lower())

    # ---------------------------------------------------------------- examples
    def example(self, cls):
        rng = self.rng
        host = rng.choices(HOST_KEYS, weights=[HOST_W[h] for h in HOST_KEYS])[0]
        rec = {"cls": cls, "host_key": host, "session": FULL_SESSION, "history": []}

        if cls == "refuse":
            intent = rng.choice(T_REFUSE)
            cq = intent
            cands = self.cands_error(host, cq, ban_label=None)
            # drop any shown label whose words the vague intent names (avoid contradictory golds)
            words = {w for w in re.findall(r"[a-z]{4,}", intent.lower())}
            cands2 = []
            for c in cands:
                keep = []
                for l in c["labels"]:
                    lt = {t for t in l["label"].split("-") if len(t) >= 4}
                    if lt and lt <= words:
                        continue
                    keep.append(l)
                c2 = dict(c); c2["labels"] = keep or c["labels"][:1]
                cands2.append(c2)
            rec.update({"intent": intent, "cands": cands2, "session": FULL_SESSION,
                        "gold": {"error": "unavailable",
                                 "reason": "the request is too ambiguous to map to one program and operation"},
                        "gold_status": "refuse"})
            return rec

        if cls == "permission":
            # (host, program) pairs whose program requires fs-write; session is read-only
            pair = rng.choice(self.fswrite_pairs)
            host, prog = pair
            labs = self.idx.labels.get((host, prog), {})
            real = [l for l in labs if not l.startswith("short-") and l not in EXCLUDE_LABELS]
            mode = rng.choice(["simple", "option"])
            if mode == "option" and real:
                label = rng.choice(real)
                info = labs[label]
                f = self.pick_file()
                hl = humanize(label)
                if info["arity"] in ("one", "optional"):
                    val = self.pick_value(label, info)
                    intent = rng.choice(T_VALUE).format(prog=prog, hl=hl, val=val, file=f,
                                                        form=self._form(info))
                else:
                    intent = rng.choice(T_OPTION).format(prog=prog, hl=hl, file=f, pat=rng.choice(PAT_POOL),
                                                         form=self._form(info))
                ban = label
            else:
                syn = self._syn(host, prog)
                intent = rng.choice(T_SIMPLE).format(prog=prog, syn=syn, file=self.pick_file())
                ban = None
            cands = self.cands_error(host, intent, ban_label=ban, force_prog=prog)
            rec.update({"intent": intent, "cands": cands, "session": RO_SESSION,
                        "gold": {"error": "unavailable",
                                 "reason": f"this session is read-only and {prog} needs write access"},
                        "gold_status": "unavailable", "program": prog, "label": ban})
            return rec

        if cls in ("hostsplit", "hostsplit_value"):
            pool = self.split_val[host] if cls == "hostsplit_value" else self.split[host]
            if not pool:
                pool = self.split[host]
            prog, label, h2 = rng.choice(pool)
            info = self.idx.labels[(h2, prog)][label]
            hl = humanize(label)
            f = self.pick_file()
            if cls == "hostsplit_value" or info["arity"] in ("one", "optional"):
                val = self.pick_value(label, info)
                intent = rng.choice(T_VALUE).format(prog=prog, hl=hl, val=val, file=f,
                                                    form=self._form(info))
            else:
                intent = rng.choice(T_OPTION).format(prog=prog, hl=hl, file=f, pat=rng.choice(PAT_POOL),
                                                     form=self._form(info))
            cands = self.cands_error(host, intent, ban_label=label, force_prog=prog)
            rec.update({"intent": intent, "cands": cands, "session": FULL_SESSION,
                        "gold": {"error": "unavailable",
                                 "reason": f"{prog} on this host has no operation labelled '{label}'"},
                        "gold_status": "unavailable", "program": prog, "label": label, "label_host": h2})
            return rec

        if cls == "history":
            pool = self.pos[host]
            prog, label2 = rng.choice(pool)
            labs = self.idx.labels[(host, prog)]
            others = [l for l in labs if l != label2 and not l.startswith("short-")
                      and l not in EXCLUDE_LABELS]
            if not others:
                return self.example("option")
            label1 = rng.choice(others)
            i1 = self.idx.labels[(host, prog)][label1]
            t1 = rng.choice(T_OPTION).format(prog=prog, hl=humanize(label1), file=self.pick_file(),
                                             pat=rng.choice(PAT_POOL), form=self._form(i1))
            i2 = self.idx.labels[(host, prog)][label2]
            intent = rng.choice(T_HISTORY).format(hl=humanize(label2))
            hist = [{"intent": t1, "assistant": {"program": prog, "operation": label1, "args": {}}}]
            q = t1 + " " + intent
            cands = self.cands_ok(host, q, prog, label2)
            rec.update({"intent": intent, "cands": cands, "session": FULL_SESSION,
                        "history": hist, "gold_status": "ok", "program": prog, "label": label2,
                        "gold": {"program": prog, "operation": label2, "args": {}}})
            return rec

        if cls == "simple":
            prog = rng.choice(self.progs)
            syn = self._syn(host, prog)
            tpls = [t for t in T_SIMPLE if "{syn}" not in t or syn]
            t = rng.choice(tpls)
            use_file = "{file}" in t
            f = self.pick_file() if use_file else None
            intent = t.format(prog=prog, syn=syn, file=f or "")
            intent = intent.strip()
            args = {"files": [f]} if f else {}
            cands = self.cands_ok(host, intent, prog, gold_label=None)
            rec.update({"intent": intent, "cands": cands, "session": FULL_SESSION,
                        "gold_status": "ok", "program": prog, "label": None,
                        "gold": {"program": prog, "operation": None, "args": args}})
            return rec

        if cls == "value":
            pool = self.pos_val[host]
            prog, label = rng.choice(pool)
            info = self.idx.labels[(host, prog)][label]
            hl = humanize(label)
            val = self.pick_value(label, info)
            tpls = list(T_VALUE)
            t = rng.choice(tpls)
            use_file = "{file}" in t
            f = self.pick_file() if use_file else None
            intent = t.format(prog=prog, hl=hl, val=val, file=f or "", form=self._form(info))
            args = {"value": val}
            if f:
                args["files"] = [f]
            if info["arity"] == "optional" and rng.random() < 0.25:
                args = {"files": [f]} if f else {}
            cands = self.cands_ok(host, intent, prog, label)
            rec.update({"intent": intent, "cands": cands, "session": FULL_SESSION,
                        "gold_status": "ok", "program": prog, "label": label,
                        "gold": {"program": prog, "operation": label, "args": args}})
            return rec

        # default: option
        pool = self.pos[host]
        prog, label = rng.choice(pool)
        info = self.idx.labels[(host, prog)][label]
        hl = humanize(label)
        t = rng.choice(T_OPTION)
        use_file = "{file}" in t
        use_pat = "{pat}" in t
        f = self.pick_file() if use_file else None
        pat = rng.choice(PAT_POOL) if use_pat else None
        intent = t.format(prog=prog, hl=hl, file=f or "", pat=pat or "", form=self._form(info))
        args = {}
        if f:
            args["files"] = [f]
        if pat:
            args["pattern"] = pat
        cands = self.cands_ok(host, intent, prog, label)
        rec.update({"intent": intent, "cands": cands, "session": FULL_SESSION,
                    "gold_status": "ok", "program": prog, "label": label,
                    "gold": {"program": prog, "operation": label, "args": args}})
        return rec


# ---------------------------------------------------------------------- rendering
# Truncation levels used to fit the token budget (eval uses syn 140 / desc 240 / label desc 150 / M 14).
LEVELS = [
    dict(syn=80, desc=140, ldesc=90, m=5, k=5),
    dict(syn=60, desc=80, ldesc=60, m=5, k=5),
    dict(syn=60, desc=0, ldesc=55, m=5, k=5),
    dict(syn=60, desc=0, ldesc=50, m=4, k=5),
    dict(syn=60, desc=0, ldesc=45, m=3, k=5),
    dict(syn=60, desc=0, ldesc=45, m=3, k=4),
    dict(syn=60, desc=0, ldesc=40, m=2, k=4),
    dict(syn=60, desc=0, ldesc=0, m=3, k=3),
]


def render(rec, lvl):
    cands = []
    for c in rec["cands"][: lvl["k"]]:
        cands.append({"program": c["program"], "synopsis": (c["synopsis"] or "")[: lvl["syn"]],
                      "description": (c["description"] or "")[: lvl["desc"]],
                      "labels": [dict(l, description=(l.get("description") or "")[: lvl["ldesc"]])
                                 for l in c["labels"][: lvl["m"]]]})
    eff_by = {c["program"]: rec["_eff"].get(c["program"], []) for c in cands}
    parts = [f"Host: {R.HOST_LABEL.get(rec['host_key'], rec['host_key'])} [host key {rec['host_key']}]",
             "Session permissions: " + rec["session"]]
    parts.append("Candidate cards for this host (only these programs and operations exist here):")
    for c in cands:
        parts.append(card_block(c, eff_by.get(c["program"], []), syn_max=140, desc_max=240,
                                lab_desc_max=150))
    if rec["history"]:
        parts.append("Earlier turns:")
        for h in rec["history"]:
            parts.append("User: " + h["intent"])
            parts.append("Assistant: " + json.dumps(h["assistant"], separators=(",", ":")))
    parts.append("Request: " + rec["intent"])
    user = "\n".join(parts)
    prompt = ("<|im_start|>system\n" + R.SYSTEM + "<|im_end|>\n<|im_start|>user\n" + user +
              "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")
    return prompt, user, cands


def tokcount(strings):
    """token counts via the pinned engine (add_special=false -> matches the MLX tokenizer for the
    chat-template text, which already starts with <|im_start|>)"""
    os.makedirs(SCRATCH, exist_ok=True)
    inp = os.path.join(SCRATCH, "strings.jsonl")
    outp = os.path.join(SCRATCH, "counts.jsonl")
    if os.path.exists(outp):
        os.remove(outp)
    with open(inp, "w") as f:
        for i, s in enumerate(strings):
            f.write(json.dumps({"id": str(i), "list": [s]}, ensure_ascii=False) + "\n")
    p = subprocess.run([BIN, "tokcount", "-", inp, outp], capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(p.stderr[-2000:])
    out = {}
    for line in open(outp):
        r = json.loads(line)
        out[int(r["id"])] = list(r["counts"].values())[0]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n-train", type=int, default=2000)
    ap.add_argument("--n-valid", type=int, default=200)
    ap.add_argument("--max-tokens", type=int, default=1024)
    ap.add_argument("--out", default=OUT_DIR)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    idx = RuntimeIndex()

    weights = {"option": 0.32, "value": 0.19, "simple": 0.15, "hostsplit": 0.12,
               "permission": 0.06, "refuse": 0.07, "history": 0.05, "hostsplit_value": 0.04}
    names = list(weights)
    ws = [weights[n] for n in names]

    stats = {}
    for split, n, seed in (("train", a.n_train, SEED), ("valid", a.n_valid, SEED + 100)):
        rng = random.Random(seed)
        g = Gen(idx, rng)
        rows = []
        for i in range(n):
            cls = rng.choices(names, weights=ws)[0]
            rec = g.example(cls)
            rec["_eff"] = {c["program"]: g.eff.get((rec["host_key"], c["program"]), [])
                           for c in rec["cands"]}
            rec["gold_str"] = json.dumps(rec["gold"], separators=(",", ":"), ensure_ascii=False)
            rows.append(rec)
        # per-row fit to the token budget: shallowest truncation level that fits
        chosen = [None] * len(rows)
        tok_of = {}
        pending = list(range(len(rows)))
        for lvl_i, lvl in enumerate(LEVELS):
            if not pending:
                break
            strs = []
            for i in pending:
                prompt, user, cands = render(rows[i], lvl)
                strs.append(prompt + rows[i]["gold_str"])
            counts = tokcount(strs)
            still = []
            for j, i in enumerate(pending):
                if counts[j] <= a.max_tokens:
                    chosen[i] = lvl_i
                    tok_of[i] = counts[j]
                else:
                    still.append(i)
            pending = still
        dropped = set(pending)
        jl = open(os.path.join(a.out, f"{split}.jsonl"), "w")
        ml = open(os.path.join(a.out, f"{split}_meta.jsonl"), "w")
        lvl_hist, k_hist, m_hist, cls_hist, host_hist = {}, {}, {}, {}, {}
        kept = 0
        for i, r in enumerate(rows):
            if i in dropped:
                continue
            lvl = LEVELS[chosen[i]]
            prompt, user, cands = render(r, lvl)
            lvl_hist[chosen[i]] = lvl_hist.get(chosen[i], 0) + 1
            k_hist[len(cands)] = k_hist.get(len(cands), 0) + 1
            for c in cands:
                m_hist[len(c["labels"])] = m_hist.get(len(c["labels"]), 0) + 1
            cls_hist[r["cls"]] = cls_hist.get(r["cls"], 0) + 1
            host_hist[r["host_key"]] = host_hist.get(r["host_key"], 0) + 1
            gold_s = r["gold_str"]
            jl.write(json.dumps({"messages": [
                {"role": "system", "content": R.SYSTEM},
                {"role": "user", "content": user},
                {"role": "assistant", "content": gold_s}]}, ensure_ascii=False) + "\n")
            eff_by = {c["program"]: r["_eff"].get(c["program"], []) for c in cands}
            schemas = [{"program": c["program"], "labels": [
                {"label": l["label"], "arity": l["arity"], "value": l["value"]} for l in c["labels"]]}
                for c in cands]
            ml.write(json.dumps({
                "id": f"{split}-{kept:05d}", "cls": r["cls"], "host_key": r["host_key"],
                "session": r["session"], "intent": r["intent"], "history": r["history"],
                "prompt": prompt, "gold": gold_s, "gold_obj": r["gold"],
                "gold_status": r["gold_status"], "program": r.get("program"),
                "label": r.get("label"), "cands": schemas, "effects": eff_by,
                "n_tokens": tok_of.get(i), "level": chosen[i], "k": len(cands),
                "m": [len(c["labels"]) for c in cands]}, ensure_ascii=False) + "\n")
            kept += 1
        jl.close()
        ml.close()
        toks = sorted(v for v in tok_of.values() if v)
        stats[split] = {"n": kept, "n_dropped_over_budget": len(dropped), "level_hist": lvl_hist,
                        "k_hist": k_hist, "m_hist": m_hist, "cls": cls_hist, "host": host_hist,
                        "tokens_median": toks[len(toks) // 2] if toks else None,
                        "tokens_p90": toks[int(0.9 * (len(toks) - 1))] if toks else None,
                        "tokens_max": max(toks) if toks else None}
        print(split, json.dumps(stats[split]))

    json.dump({"seed": SEED, "stats": stats, "max_tokens": a.max_tokens, "k_train": K_TRAIN,
               "m_train": M_TRAIN, "levels": LEVELS, "weights": weights},
              open(os.path.join(a.out, "gen_stats.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
