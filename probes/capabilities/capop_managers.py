#!/usr/bin/env python3
"""probes/capabilities/capop_managers.py — 2-R73: the package-manager operation matrix.

Builds docs/2-research/data/program-surface/CAPOP-managers.json (schema capop-v1) from
  probes/capabilities/capop_matrix_src.py        the T5 curated candidate matrix
  data/docs/<family>/<sec>/<tool>.json           T1 man page (synopsis, description, options, FILES, ENV)
  data/cards/<snap>/<tool>/card.json             card options (forms), config_files, env_vars, outcome
  data/packages/<snap>/raw/managers/help/*.txt   help captures (+ sub-command help for dnf5)
  data/programs/<snap>/subcommands/…jsonl        sub-command node captures (help text of `tool sub --help`)
  data/packages/<snap>/config.json               observed config entries (protocol 25 observed plane)

Every row of the curated matrix is a CANDIDATE: the builder confirms the op token against the
captured evidence (help command list, synopsis, option forms, sub-command capture; prose only
when the row asks for it), resolves the key options / non-interactive / dry-run forms against
the option forms the tool's card and doc page actually hold, attaches the config surface, and
computes the L0–L3 level per host (protocol 34 §3).  Unconfirmed candidates stay in the cell
as residue (never counted as coverage).
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import capop_matrix_src as SRC  # noqa: E402

OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPOP-managers.json")

HOSTS = {
    "ubuntu": {"snap": "ubuntu-26.04-arm64-2026-12-26", "psnap": "ubuntu-26.04-arm64-2026-12-26", "docs": "ubuntu"},
    "debian": {"snap": "debian-13-arm64-2026-12-26", "psnap": "debian-13-arm64-2026-12-26", "docs": "debian"},
    "fedora": {"snap": "fedora-45-arm64-2026-12-26", "psnap": "fedora-45-arm64-2026-12-26", "docs": "fedora"},
    "arch": {"snap": "arch-arm64-2026-12-26", "psnap": "arch-arm64-2026-12-26", "docs": "arch"},
    "opensuse": {"snap": "opensuse-tumbleweed-arm64-2026-12-26", "psnap": "opensuse-tumbleweed-arm64-2026-12-26", "docs": "opensuse"},
    "alpine": {"snap": "alpine-3.24-arm64-2026-12-26", "psnap": "alpine-3.24-arm64-2026-12-26", "docs": "alpine"},
    "gentoo": {"snap": "gentoo-arm64-2026-12-26", "psnap": "gentoo-arm64-2026-12-26", "docs": "gentoo"},
    "nixos": {"snap": "nixos-26.11-arm64-2026-12-26", "psnap": "nixos-26.11-arm64-2026-12-26", "docs": "nixos"},
    "macos": {"snap": "macos-27.3-arm64-2026-12-23", "psnap": "macos-27.3-arm64-2026-12-23",
              "pkgsnap": "macos-27.3-arm64-2026-12-25", "docs": "macos"},
}

MANAGERS = [
    {"id": "apt", "label": "apt / apt-get", "tier": "high-level", "hosts": ["ubuntu", "debian"], "primary": "apt-get",
     "helpers": ["apt", "apt-cache", "apt-mark", "dpkg", "dpkg-query"]},
    {"id": "dpkg", "label": "dpkg", "tier": "low-level", "hosts": ["ubuntu", "debian"], "primary": "dpkg",
     "helpers": ["dpkg-query", "dpkg-deb"]},
    {"id": "dnf", "label": "dnf5", "tier": "high-level", "hosts": ["fedora"], "primary": "dnf5",
     "helpers": ["dnf", "microdnf", "rpm", "rpmquery"]},
    {"id": "rpm", "label": "rpm", "tier": "low-level", "hosts": ["fedora", "opensuse"], "primary": "rpm",
     "helpers": ["rpmquery", "rpmkeys", "rpmdb"]},
    {"id": "pacman", "label": "pacman", "tier": "high-level", "hosts": ["arch"], "primary": "pacman",
     "helpers": ["makepkg", "repo-add", "pacman-key"]},
    {"id": "zypper", "label": "zypper", "tier": "high-level", "hosts": ["opensuse"], "primary": "zypper", "helpers": []},
    {"id": "emerge", "label": "emerge (portage)", "tier": "high-level", "hosts": ["gentoo"], "primary": "emerge",
     "helpers": ["ebuild", "equery", "eclean", "eselect", "portageq", "qlist"]},
    {"id": "nix", "label": "nix-env / nixos-rebuild", "tier": "high-level", "hosts": ["nixos"], "primary": "nix-env",
     "helpers": ["nixos-rebuild", "nix", "nix-store", "nix-channel", "nix-collect-garbage", "nix-build", "nix-shell"]},
    {"id": "apk", "label": "apk", "tier": "high-level", "hosts": ["alpine"], "primary": "apk", "helpers": []},
    {"id": "brew", "label": "brew", "tier": "high-level", "hosts": ["macos"], "primary": "brew", "helpers": []},
]

_sha_cache: dict[str, str] = {}


def sha_of(path: str) -> str:
    if path not in _sha_cache:
        h = hashlib.sha256()
        with open(path, "rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        _sha_cache[path] = h.hexdigest()
    return _sha_cache[path]


def rel(path: str) -> str:
    return os.path.relpath(path, REPO)


def jload(path: str):
    with open(path, "rb") as fh:
        return json.loads(fh.read())


# --------------------------------------------------------------------------- facts per tool
HELP_OPT_RE = re.compile(r"^\s{1,10}((--[A-Za-z0-9][A-Za-z0-9-]+|-[A-Za-z0-9])(?:,\s*(--[A-Za-z0-9][A-Za-z0-9-]+|-[A-Za-z0-9]))?)\s{2,}\S")
SUBHELP_OPT_RE = re.compile(r"^\s{1,10}((--[A-Za-z0-9][A-Za-z0-9-]+|-[A-Za-z0-9])(?:,\s*(--[A-Za-z0-9][A-Za-z0-9-]+|-[A-Za-z0-9]))?)(?:[=\[][^\s]*)?\s{2,}\S")
ENV_RE = re.compile(r"\b((?:HOMEBREW|DNF|APT|DPKG|PORTAGE|ZYPP|NIX|RPM|PACMAN|APK)_[A-Z0-9_]{2,})\b")


class Facts:
    """Evidence facts for one tool in one host family."""

    def __init__(self, host: str, tool: str):
        self.host, self.tool = host, tool
        h = HOSTS[host]
        self.snap, self.psnap = h["snap"], h["psnap"]
        self.doc_path = None
        self.synopsis = ""
        self.description = ""
        self.doc_optdesc = ""
        self.doc_forms: set[str] = set()
        self.doc_labels: dict[str, list[str]] = {}
        self.doc_files: list[str] = []
        self.doc_env: list[str] = []
        self.doc_conf_keys: list[str] = []
        self.doc_sha = None
        self.card_path = None
        self.card_forms: set[str] = set()
        self.card_labels: dict[str, list[str]] = {}
        self.card_sha = None
        self.help_files: list[str] = []
        self.help_text = ""
        self.help_forms: set[str] = set()
        self.subcmd_path = None
        self.subcmd_nodes: list[tuple] = []
        self.subcmd_forms: set[str] = set()
        self.subcmd_texts: list[str] = []
        self._load()

    def _load(self):
        docs_dir = os.path.join(REPO, "data", "docs", HOSTS[self.host]["docs"])
        cands = []
        for sec in sorted(os.listdir(docs_dir)) if os.path.isdir(docs_dir) else []:
            p = os.path.join(docs_dir, sec, self.tool + ".json")
            if os.path.exists(p):
                cands.append(p)
        if cands:
            self.doc_path = cands[0]
            d = jload(self.doc_path)
            self.doc_sha = sha_of(self.doc_path)
            self.synopsis = d.get("synopsis") or ""
            self.description = d.get("description") or ""
            for o in d.get("options") or []:
                lab = o.get("label")
                forms = [f.get("form") for f in (o.get("forms") or []) if f.get("form")]
                for f in forms:
                    self.doc_forms.add(f)
                if lab:
                    self.doc_labels.setdefault(lab, []).extend(forms)
                m = re.search(r"Configuration Item:\s*([A-Za-z0-9_:%.-]+)", o.get("description") or "")
                if m:
                    self.doc_conf_keys.append(m.group(1).rstrip(".,;"))
                self.doc_optdesc += " " + (o.get("description") or "")
            for f in d.get("files") or []:
                p = f.get("path") if isinstance(f, dict) else f
                if p:
                    self.doc_files.append(p)
            for e in d.get("environment") or []:
                n = e.get("name") if isinstance(e, dict) else e
                if n:
                    self.doc_env.append(n)
        card = os.path.join(REPO, "data", "cards", self.snap, self.tool, "card.json")
        if os.path.exists(card):
            self.card_path = card
            c = jload(card)
            self.card_sha = sha_of(card)
            for o in (c.get("options") or {}).get("value") or []:
                lab = o.get("label")
                forms = [f.get("form") for f in (o.get("forms") or []) if f.get("form")]
                self.card_forms.update(forms)
                if lab:
                    self.card_labels.setdefault(lab, []).extend(forms)
        hdir = os.path.join(REPO, "data", "packages", h_pkgsnap(self.host), "raw", "managers", "help")
        if os.path.isdir(hdir):
            names = sorted(os.listdir(hdir))
            if self.tool == "brew":
                picks = [n for n in names if n.startswith("brew")]
            else:
                picks = [n for n in names if n.startswith(self.tool + ".help")]
            for n in picks:
                p = os.path.join(hdir, n)
                self.help_files.append(rel(p))
                with open(p, "r", encoding="utf-8", errors="replace") as fh:
                    self.help_text += "\n" + fh.read()
            for line in self.help_text.splitlines():
                m = HELP_OPT_RE.match(line)
                if m:
                    for g in m.groups():
                        if g:
                            self.help_forms.add(g.strip().rstrip(","))
        # sub-command captures
        sc = os.path.join(REPO, "data", "programs", self.psnap, "subcommands", "subcommands.jsonl")
        if not os.path.exists(sc):
            sc = os.path.join(REPO, "data", "programs", self.psnap, "subcommands.jsonl")
        if os.path.exists(sc):
            self.subcmd_path = rel(sc)
            nodes = {}
            for line in open(sc, "r", encoding="utf-8"):
                r = json.loads(line)
                if r.get("program") != self.tool:
                    continue
                k = tuple(r.get("path") or [])
                e = nodes.setdefault(k, {"help": False, "text_file": None, "rc": None, "argv": None})
                if r.get("help_like") and not e["help"]:
                    e["help"] = True
                    e["text_file"] = r.get("text_file")
                    e["rc"] = r.get("rc")
                    e["argv"] = r.get("argv")
            self.subcmd_nodes = [(k, v) for k, v in nodes.items()]
            for k, v in self.subcmd_nodes:
                tf = v.get("text_file")
                if tf:
                    tp = os.path.join(REPO, "data", "programs", self.psnap, tf)
                    if os.path.exists(tp):
                        txt = open(tp, "r", encoding="utf-8", errors="replace").read()
                        self.subcmd_texts.append(txt)
                        for line in txt.splitlines():
                            m = SUBHELP_OPT_RE.match(line)
                            if m:
                                for g in m.groups():
                                    if g:
                                        self.subcmd_forms.add(g.strip().rstrip(","))

    # --- option form sets -------------------------------------------------
    @property
    def all_forms(self) -> set:
        return self.doc_forms | self.card_forms | self.help_forms | self.subcmd_forms

    def form_source(self, form: str) -> str | None:
        if form in self.card_forms:
            return "card"
        if form in self.doc_forms:
            return "doc"
        if form in self.help_forms or form in self.subcmd_forms:
            return "help-capture"
        return None

    def resolve_option(self, cand: str) -> dict:
        """Resolve an option candidate ("a/b" = any) against the captured option forms."""
        alts = cand.split("/")
        hits = [a for a in alts if self.form_source(a)]
        if not hits:
            return {"candidate": cand, "forms": [], "source": None}
        # prefer the long form when several resolved
        longs = [h for h in hits if h.startswith("--")]
        best = longs[0] if longs else hits[0]
        lab = None
        for name, forms in list(self.card_labels.items()) + list(self.doc_labels.items()):
            if best in forms:
                lab = name
                break
        return {"candidate": cand, "forms": hits, "form": best, "label": lab, "source": self.form_source(best)}


def h_pkgsnap(host: str) -> str:
    return HOSTS[host].get("pkgsnap", HOSTS[host]["snap"])


# --------------------------------------------------------------------------- token confirmation
CMDLIST_RE = re.compile(r"^\s{0,10}([a-z][a-z0-9][a-z0-9-]*)(?:,\s*[a-z0-9-]+)*\s{2,}\S")
OBSERVED: dict[str, list] = {}  # host -> observed config entries (filled in main)
CONFIRM_ORDER = ["help", "option", "files", "observed", "synopsis", "subcmd", "usage", "description"]


def confirm_token(f: Facts, token, kind: str, check: str) -> dict:
    """Return {confirm, source, quote}.  confirm in help|synopsis|option|subcmd|description|
    usage|negative|unconfirmed."""
    if kind == "usage" or token is None:
        return {"confirm": "usage", "source": "usage-line", "quote": "default action / form documented by the usage line"}
    groups = token if isinstance(token, list) else [token]
    results = []
    for g in groups:
        alts = [g] if (kind in ("config", "file") or g.startswith("/")) else g.split("/")
        found = None
        for a in alts:
            a = a.strip()
            if not a:
                continue
            if kind in ("config", "file"):
                for df in f.doc_files:
                    if df.startswith(a) or a in df:
                        found = ("files", "docs FILES: " + df)
                        break
                if not found and kind == "file" and f.description and a in f.description:
                    found = ("description", "docs prose mentions " + a)
                if not found and a.startswith("/"):
                    for e in OBSERVED.get(f.host, []):
                        if e["path"].startswith(a):
                            found = ("observed", "host snapshot entry " + e["path"])
                            break
                if not found and not a.startswith("/"):
                    # a config key: look in the docs option descriptions and the prose
                    if a in f.doc_optdesc:
                        found = ("description", "docs option description mentions " + a)
                    elif re.search(r"(?<![A-Za-z0-9_])" + re.escape(a) + r"(?![A-Za-z0-9_])", f.description):
                        found = ("description", "docs prose mentions " + a)
                continue
            # 1. command list line in the help capture
            if not a.startswith("-"):
                for line in f.help_text.splitlines():
                    m = CMDLIST_RE.match(line)
                    if m and m.group(1) == a:
                        found = ("help", line.strip()[:140])
                        break
                if not found:
                    # a bare command list (brew commands: one name per line) or a usage line
                    for line in f.help_text.splitlines():
                        s = line.strip()
                        if s == a:
                            found = ("help", "command list line: " + a)
                            break
                    if not found and re.search(r"(?m)^\s*(?:Usage:\s+)?\w[\w.-]*\s+" + re.escape(a) + r"\b", f.help_text):
                        found = ("help", "usage line names " + a)
                if not found and re.search(r"(?m)^\s*" + re.escape(a) + r"\s+-\s+\S", f.help_text):
                    found = ("help", "short usage list names " + a)
            if found:
                break
            # 2. option forms (flag tokens)
            if a.startswith("-") and f.form_source(a):
                found = ("option", "%s forms (%s)" % (a, f.form_source(a)))
                break
            # 3. synopsis (structured usage)
            if re.search(r"(?<![A-Za-z0-9-])" + re.escape(a) + r"(?![A-Za-z0-9-])", f.synopsis):
                found = ("synopsis", "synopsis")
                break
            # 4. sub-command capture node
            if any(k and k[0] == a for k, _ in f.subcmd_nodes):
                found = ("subcmd", "sub-command capture node '%s'" % a)
                break
            # 5. command list in the usage of the help text (fallback free-form: "  a - desc")
            if not a.startswith("-"):
                m = re.search(r"(?m)^\s{0,6}" + re.escape(a) + r"\s+-\s+\S", f.help_text)
                if m:
                    found = ("help", m.group(0).strip()[:140])
                    break
            # 6. prose (weaker; only when the row asks for it)
            if check == "description" and f.description:
                if a.startswith("-"):
                    if re.search(r"(?<![A-Za-z0-9-])" + re.escape(a) + r"(?![A-Za-z0-9-])", f.description):
                        found = ("description", "docs prose mentions " + a)
                        break
                else:
                    pat = r"(?:`|\"|')" + re.escape(a) + r"(?:`|\"|')|(?:\n)\s*" + re.escape(a) + r"\s+-\s|\b" + re.escape(a) + r"\s+-\s+\w"
                    if re.search(pat, f.description):
                        found = ("description", "docs prose lists " + a)
                        break
        results.append(found)
    if all(results):
        srcs = sorted({r[0] for r in results}, key=CONFIRM_ORDER.index)
        return {"confirm": srcs[0], "source": "; ".join(r[0] for r in results),
                "quote": " | ".join(r[1] for r in results)[:300]}
    return {"confirm": "unconfirmed", "source": None, "quote": None}


# --------------------------------------------------------------------------- observed config
def observed_config(host: str) -> list[dict]:
    p = os.path.join(REPO, "data", "packages", h_pkgsnap(host), "config.json")
    if not os.path.exists(p):
        return []
    return jload(p).get("entries_list") or []


def main() -> int:
    ops = {o[0]: {"op": o[0], "capability": o[1], "verb": o[2], "object": o[3], "definition": o[4],
                  "effects": {"state": SRC.EFFECTS[o[0]][0], "artifacts": SRC.EFFECTS[o[0]][1]}} for o in SRC.OPS}
    facts: dict[tuple, Facts] = {}
    obs: dict[str, list] = {h: observed_config(h) for h in HOSTS}
    OBSERVED.update(obs)

    def F(host, tool):
        if (host, tool) not in facts:
            try:
                facts[(host, tool)] = Facts(host, tool)
            except Exception as e:  # noqa: BLE001
                sys.stderr.write(f"facts fail {host} {tool}: {e}\n")
                facts[(host, tool)] = Facts.__new__(Facts)
        return facts[(host, tool)]

    cells = []
    for mgr in MANAGERS:
        mid = mgr["id"]
        cfg = SRC.CONFIG[mid]
        for op in SRC.OP_IDS:
            row = SRC.M[mid].get(op)
            if row is None:
                sys.stderr.write(f"MISSING row {mid} {op}\n")
                continue
            (tool, form, token, kind, opts, yes, dry, priv, status, check, note) = row
            host = mgr["hosts"][0]
            f = F(host, tool)
            conf = confirm_token(f, token, kind, check) if status != "absent" else \
                {"confirm": "negative", "source": "curated", "quote": "no such verb in the tool's captured help/synopsis (reviewed)"}
            resolved = [f.resolve_option(c) for c in (opts or [])]
            key_options = [{"form": r["form"], "label": r.get("label"), "source": r["source"]} for r in resolved if r.get("form")]
            unresolved_opts = [r["candidate"] for r in resolved if not r.get("form")]
            def _one(c):
                if not c:
                    return None
                r = f.resolve_option(c if isinstance(c, str) else "/".join(c))
                return {"form": r["form"], "label": r.get("label"), "source": r["source"]} if r.get("form") else \
                    {"candidate": c, "form": None}
            yes_r, dry_r = _one(yes), _one(dry)
            # config surface
            keys = [k for k, ap in cfg["keys"] if ap == "*" or ap == ["*"] or op in ap]
            envs = [e for e, ap in cfg["env"] if ap == "*" or ap == ["*"] or op in ap]
            envs += list(f.doc_env)
            files = list(f.doc_files)
            for x in cfg.get("files", []):
                if x not in files:
                    files.append(x)
            # observed (per host)
            level = {}
            host_obs = {}
            for h in mgr["hosts"]:
                ent = [e for e in obs[h] if any(e["path"].startswith(p) for p in cfg["prefix"])]
                host_obs[h] = {"entries": len(ent), "sample": [e["path"] for e in ent[:4]]}
                if status == "absent":
                    lv = "L0"
                elif ent and (keys or envs):
                    lv = "L3"
                elif keys or envs or f.doc_files:
                    lv = "L2"
                else:
                    lv = "L1"
                if status != "absent" and conf["confirm"] == "unconfirmed":
                    lv = "L1"  # unconfirmed op: only asserted as unlocked
                level[h] = lv
            sources = []
            pkgs = os.path.join(REPO, "data", "packages", h_pkgsnap(mgr["hosts"][0]), "managers.json")
            present_names = set()
            if os.path.exists(pkgs):
                present_names = set(jload(pkgs).get("present_names") or [])
            present = bool(tool in present_names or f.card_path)
            pre = {"present": present, "privilege": priv,
                   "network": op in ("search", "info", "install", "upgrade-all", "upgrade-one", "add-repo",
                                     "refresh-index", "build-from-source"),
                   "config": op in ("search", "info", "install", "upgrade-all", "upgrade-one", "add-repo",
                                    "remove-repo", "refresh-index")}
            if f.doc_path and (tool in (f.tool,) and (conf["confirm"] in ("synopsis", "description") or kind in ("flag", "subcommand"))):
                sources.append({"kind": "docs", "file": rel(f.doc_path), "sha256": f.doc_sha[:16]})
            if f.help_files:
                sources.append({"kind": "help-capture", "file": f.help_files[0], "n_files": len(f.help_files)})
            if f.card_path:
                sources.append({"kind": "card", "file": rel(f.card_path), "sha256": f.card_sha[:16]})
            if f.subcmd_path and f.subcmd_nodes:
                sources.append({"kind": "subcommand-capture", "file": f.subcmd_path, "nodes": len(f.subcmd_nodes)})
            if host_obs.get(host, {}).get("entries"):
                sources.append({"kind": "observed-config", "file": "data/packages/%s/config.json" % h_pkgsnap(host),
                                "entries": host_obs[host]["entries"]})
            cell = {
                "cell_id": f"{mid}:{op}", "op": op, "capability": ops[op]["capability"], "manager": mid,
                "hosts": mgr["hosts"], "tool": tool, "form": form, "token": token, "kind": kind, "status": status,
                "confirm": conf["confirm"], "confirm_quote": conf["quote"],
                "key_options": key_options, "unresolved_options": unresolved_opts,
                "non_interactive": yes_r, "dry_run": dry_r, "privilege": priv,
                "effects": ops[op]["effects"], "effects_basis": "derived: op semantics (curated)",
                "preconditions": pre,
                "exit_semantics": EXIT_SEMANTICS[mid],
                "config": {"keys": keys, "files": files, "env": sorted(set(envs))},
                "level": level, "observed": host_obs, "evidence": sources, "note": note,
            }
            cells.append(cell)

    # ------------------------------------------------------------------ census
    by_op = {}
    for op in SRC.OP_IDS:
        cs = [c for c in cells if c["op"] == op]
        by_op[op] = {
            "cells": len(cs),
            "status": {k: sum(1 for c in cs if c["status"] == k) for k in ("present", "partial", "absent")},
            "confirm": {k: sum(1 for c in cs if c["confirm"] == k) for k in CONFIRM_KINDS},
            "levels": {k: sum(1 for c in cs if c["level"][c["hosts"][0]] == k) for k in ("L0", "L1", "L2", "L3")},
        }
    # level census over families (each cell counts once at the level of its first host)
    lvl_fam = {}
    for op in SRC.OP_IDS:
        cs = [c for c in cells if c["op"] == op]
        lvl_fam[op] = {k: sum(1 for c in cs if c["level"][c["hosts"][0]] == k) for k in ("L0", "L1", "L2", "L3")}
        by_op[op]["levels"] = lvl_fam[op]
    n_fields = ["form", "tool", "token", "kind", "key_options", "non_interactive", "dry_run", "privilege",
                "preconditions", "effects", "exit_semantics", "config", "level", "evidence"]
    fill = {}
    for fld in n_fields:
        if fld == "form":
            n = sum(1 for c in cells if c["form"])
        elif fld == "key_options":
            n = sum(1 for c in cells if c["key_options"])
        elif fld == "non_interactive":
            n = sum(1 for c in cells if c["non_interactive"] and c["non_interactive"].get("form"))
        elif fld == "dry_run":
            n = sum(1 for c in cells if c["dry_run"] and c["dry_run"].get("form"))
        elif fld == "config":
            n = sum(1 for c in cells if (c["config"]["keys"] or c["config"]["files"] or c["config"]["env"]))
        elif fld == "level":
            n = sum(1 for c in cells if c["level"][c["hosts"][0]] != "L0" or c["status"] == "absent")
        else:
            n = sum(1 for c in cells if c.get(fld) not in (None, "", [], {}))
        fill[fld] = {"cells": n, "of": len(cells)}
    confirmed = sum(1 for c in cells if c["confirm"] not in ("unconfirmed",))
    impl = sum(1 for c in cells if c["status"] in ("present", "partial"))
    out = {
        "schema": "capop-v1", "round": "2-R73", "built": "2026-12-26", "protocol": "34 (v0.1)",
        "matrix": {"ops": len(SRC.OPS), "managers": len(MANAGERS), "cells": len(cells),
                   "status": {k: sum(1 for c in cells if c["status"] == k) for k in ("present", "partial", "absent")},
                   "confirm": {k: sum(1 for c in cells if c["confirm"] == k) for k in CONFIRM_KINDS},
                   "implemented_cells": impl, "unconfirmed_cells": len(cells) - confirmed},
        "field_fill": fill,
        "ops": [ops[o] for o in SRC.OP_IDS],
        "managers": MANAGERS,
        "level_census_by_family": lvl_fam,
        "census_by_op": by_op,
        "exit_semantics": EXIT_SEMANTICS,
        "config_surface": {m: {"keys": [[k, ap] for k, ap in SRC.CONFIG[m]["keys"]], "env": [[e, ap] for e, ap in SRC.CONFIG[m]["env"]],
                               "prefix": SRC.CONFIG[m]["prefix"], "files": SRC.CONFIG[m].get("files", [])} for m in SRC.M},
        "host_observed": {h: {"config_entries": len(obs[h]), "packages_snapshot": h_pkgsnap(h)} for h in HOSTS},
        "cells": cells,
    }
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=0)
        fh.write("\n")
    print(json.dumps({"out": rel(OUT), "bytes": os.path.getsize(OUT), "matrix": out["matrix"],
                      "field_fill": fill}, indent=1))
    return 0


CONFIRM_KINDS = ["help", "option", "synopsis", "subcmd", "files", "observed", "description", "usage", "negative", "unconfirmed"]

EXIT_SEMANTICS = {
    "apt": {"text": "0 success; 100 package-manager error (dpkg failure, unresolved deps); 1 abort/usage error", "basis": "curated (apt-get(8) EXIT STATUS not captured by the docs store)"},
    "dpkg": {"text": "0 success; 1 error (non-fatal); 2 fatal error", "basis": "curated (dpkg(1) exit-status section not captured)"},
    "dnf": {"text": "0 success; 1 error; non-zero = failure", "basis": "curated (dnf5 help carries no exit table)"},
    "rpm": {"text": "0 success; non-zero (1) on error", "basis": "curated (rpm(8) exit-status section not captured)"},
    "pacman": {"text": "0 success; 1 error", "basis": "curated (pacman(8) has no exit-status section)"},
    "zypper": {"text": "0 success; 1 error; 2 invalid arguments; 100-106 zypper-specific (documented in zypper(8), not captured)", "basis": "curated"},
    "emerge": {"text": "0 success; non-zero = failure", "basis": "curated (emerge(1) exit codes not captured)"},
    "nix": {"text": "0 success; 1 error", "basis": "curated"},
    "apk": {"text": "0 success; non-zero = failure (apk help carries no exit table)", "basis": "curated"},
    "brew": {"text": "0 success; 1 error", "basis": "curated"},
}

if __name__ == "__main__":
    raise SystemExit(main())
