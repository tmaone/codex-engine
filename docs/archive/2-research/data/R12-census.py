#!/usr/bin/env python3
"""R-IMPL-12 host census: man pages, --help, completions and option extraction.

Probe (default): enumerate executables, seeded sample of 40, run bounded probes
(man -w bounded; --help under sandbox-exec no-net, empty env, 500 ms wall), write
data/R12-census.json and data/R12-census-help/<name>.txt.

Summarize (--summarize): read the JSON, print the roll-up used in the report.

No installs, no sudo, no writes outside the research data dir and scratch.
"""
import argparse, json, os, pathlib, random, re, shutil, signal, subprocess, sys, time

ROOT = pathlib.Path("/Users/mds/codex-engine/docs/20-implementation/research")
DATA = ROOT / "data"
HELPDIR = DATA / "R12-census-help"
SCRATCH = pathlib.Path(os.environ.get("TMPDIR", "/tmp")) / "r12-census"
OUT = DATA / "R12-census.json"
SEED = 20261222
SAMPLE_N = 40
HELP_WALL_S = 0.5

DIRS = ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/bin", "/usr/sbin", "/bin", "/sbin"]
DENY = {
    "shutdown", "reboot", "halt", "diskutil", "fdisk", "dd", "launchctl", "kill", "sudo",
    "su", "rm", "rmdir", "mv", "cp", "chmod", "chown", "chgrp", "mkdir", "ln", "install",
    "yes", "pkill", "killall", "mkfs", "newfs", "newfs_hfs", "newfs_apfs", "fsck", "fsck_hfs",
    "fsck_apfs", "mount", "umount", "nvram", "csrutil", "tccutil", "spctl", "srm", "shred",
    "sysctl", "reboot", "dmesg", "kextload", "kextunload", "softwareupdate", "asr", "screencapture",
}
# hosted baseline / seed probe list (§7.7 catalogue + round 20-15 exit tools)
BASELINE = [
    "rg", "fd", "fzf", "jq", "yq", "sd", "bat", "eza", "delta", "dust", "btm", "procs",
    "hyperfine", "zoxide", "tealdeer", "trash", "just", "git", "brew", "systemctl",
    "curl", "tar", "ssh", "grep", "sed", "awk", "find", "ls", "gh", "docker", "carapace",
]

FLAG_LONG = re.compile(r"--[A-Za-z0-9][A-Za-z0-9_.+-]*")
FLAG_SHORT = re.compile(r"(?<![\w-])-[A-Za-z0-9?](?![\w-])")


# ---------------------------------------------------------------- enumeration
def enumerate_pool():
    by_dir, raw = {}, {}
    for d in DIRS:
        n = 0
        try:
            it = os.scandir(d)
        except OSError:
            by_dir[d] = 0
            continue
        with it:
            for e in it:
                try:
                    if not e.is_file(follow_symlinks=True):
                        continue
                except OSError:
                    continue
                if not os.access(e.path, os.X_OK):
                    continue
                n += 1
                rp = os.path.realpath(e.path)
                raw.setdefault(rp, []).append((d, e.name))
        by_dir[d] = n
    keys = {}
    for rp, entries in raw.items():
        names = sorted({nm for _, nm in entries})
        # representative: shortest name then alphabetical (e.g. gcc before gcc-15)
        rep = sorted(names, key=lambda s: (len(s), s))[0]
        dirs = sorted({d for d, _ in entries})
        tier = "T1" if any(d.startswith("/opt/homebrew") for d in dirs) else "T0"
        keys[rep] = {"name": rep, "realpath": rp, "dirs": dirs, "aliases": names, "tier": tier}
    return keys, raw, by_dir


# ---------------------------------------------------------------- probes
def run(cmd, timeout, env=None, cwd=None, sandbox=None):
    """Run cmd, kill the whole process group on timeout. Returns (rc, out, err, timed_out, ms)."""
    full = (["sandbox-exec", "-f", sandbox] + cmd) if sandbox else cmd
    t0 = time.time()
    try:
        p = subprocess.run(full, capture_output=True, timeout=timeout, env=env, cwd=cwd,
                           stdin=subprocess.DEVNULL, start_new_session=True)
        ms = int((time.time() - t0) * 1000)
        return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace"), False, ms
    except subprocess.TimeoutExpired as e:
        ms = int((time.time() - t0) * 1000)
        out = (e.stdout or b"").decode("utf-8", "replace")
        err = (e.stderr or b"").decode("utf-8", "replace")
        # best-effort group kill is handled by subprocess for the child itself; orphaned
        # grandchildren (rare for --help) are noted, not chased.
        return -9, out, err, True, ms
    except Exception as e:  # noqa: BLE001
        return -1, "", f"probe error: {e}", False, int((time.time() - t0) * 1000)


def parse_tree_detail(tree):
    """Structural read of `mandoc -T tree`: sections, option items (It/TP with Fl), description presence."""
    nodes = []
    for line in tree.splitlines():
        m = re.match(r"^(\s*)(.+?)\s\((elem|block|head|body|text)\)", line)
        if m:
            nodes.append((len(m.group(1)), m.group(2).strip(), m.group(3)))
    # sections: head child of Sh/SH
    secs, cur = [], ""
    for i, (ind, mac, kind) in enumerate(nodes):
        if mac in ("Sh", "SH") and kind == "head":
            for j in range(i + 1, min(i + 4, len(nodes))):
                if nodes[j][2] == "text":
                    cur = nodes[j][1].upper()
                    secs.append(cur)
                    break
        if mac in ("Sh", "SH") and kind == "block" and i > 0:
            pass
    fl_total = sum(1 for (_, mac, kind) in nodes if mac == "Fl")
    # option items: It/TP/HP/IP blocks whose head holds a flag token; prose in body
    # layouts seen: mdoc `It Fl`; man(7) `TP`; clap_mangen `HP` head + sibling `IP` body; curl `IP` head + body
    items, with_desc, opt_flags, opt_shorts = 0, 0, [], []
    idx = [i for i, (_, mac, k) in enumerate(nodes) if mac in ("It", "TP", "HP", "IP") and k == "block"]
    blocks = []
    for i in idx:
        bind = nodes[i][0]
        end = len(nodes)
        for j in range(i + 1, len(nodes)):
            if nodes[j][0] <= bind and nodes[j][2] in ("block", "elem"):
                end = j
                break
        region = nodes[i + 1:end]
        body_start = None
        for k, (ind, mac, kind) in enumerate(region):
            if kind == "body":
                body_start = k
                break
        head = region[:body_start] if body_start is not None else region
        body = region[body_start:] if body_start is not None else []
        head_txt = " ".join(mac for (_, mac, kind) in head if kind == "text")
        head_txt_n = (head_txt.replace("\\fB", "").replace("\\fI", "").replace("\\fR", "")
                      .replace("\\fP", "").replace("\\-", "-")).strip()
        head_flags_all = set(FLAG_LONG.findall(head_txt_n)) | set(FLAG_SHORT.findall(head_txt_n))
        head_flags = sorted({f for f in head_flags_all if f.startswith("--")})
        head_shorts = sorted({f for f in head_flags_all if not f.startswith("--")})
        has_macro = any(mac == "Fl" for (_, mac, kind) in head)
        has_flag = has_macro or (bool(head_flags) and len(head_txt_n) < 80) or (
            bool(FLAG_SHORT.findall(head_txt_n)) and len(head_txt_n) < 40)
        blocks.append({"macro": mac, "has_flag": has_flag, "flags": head_flags,
                       "shorts": head_shorts,
                       "desc": sum(len(mac2) for (_, mac2, kind) in body if kind == "text")})
    layouts = {}
    for b_i, b in enumerate(blocks):
        if not b["has_flag"]:
            continue
        layouts[b["macro"]] = layouts.get(b["macro"], 0) + 1
        items += 1
        opt_flags.extend(b["flags"])
        opt_shorts.extend(b.get("shorts", []))
        d = b["desc"]
        if d < 10:
            for nb in blocks[b_i + 1:b_i + 2]:
                d += nb["desc"]
        if d >= 10:
            with_desc += 1
    # asciidoc-style layout (git.1): bare text line holding a flag spec + following RS block as prose
    n = len(nodes)
    for i, (ind, mac, kind) in enumerate(nodes):
        if kind != "text":
            continue
        raw = mac.strip()
        if not raw.startswith("\\-") or len(raw) > 64:
            continue
        if not (FLAG_LONG.findall(raw.replace("\\-", "-")) or FLAG_SHORT.findall(raw.replace("\\-", "-"))):
            continue
        # description: an RS block within the next few nodes
        desc_txt = 0
        for j in range(i + 1, min(i + 5, n)):
            if nodes[j][1] == "RS" and nodes[j][2] == "block":
                for k2 in range(j + 1, min(j + 30, n)):
                    if nodes[k2][2] == "text":
                        desc_txt += len(nodes[k2][1])
                    if nodes[k2][0] <= nodes[j][0] and nodes[k2][2] in ("block", "elem"):
                        break
                break
        if desc_txt >= 10:
            layouts["TEXT+RS"] = layouts.get("TEXT+RS", 0) + 1
            items += 1
            with_desc += 1
            opt_flags.extend(FLAG_LONG.findall(raw.replace("\\-", "-")))
    opt_flags = sorted(set(opt_flags))
    opt_shorts = sorted(set(opt_shorts))
    return {"sections": secs, "fl_total": fl_total, "opt_items": items,
            "opt_items_with_desc": with_desc, "opt_flags": opt_flags,
            "opt_shorts": opt_shorts[:120], "layouts": layouts}


def man_probe(name):
    res = {"found": False, "path": None, "sections": [], "markup": None, "parse_ok": False,
           "rc": None, "timed_out": False, "ms": None}
    rc, out, err, to, ms = run(["man", "-w", name], timeout=4)
    res["rc"], res["timed_out"], res["ms"] = rc, to, ms
    path = out.strip().splitlines()[0].strip() if out.strip() else ""
    if rc != 0 or not path or not os.path.isfile(path):
        res["path"] = path or None
        return res
    res["found"] = True
    res["path"] = path
    rc2, tree, err2, to2, _ = run(["mandoc", "-T", "tree", path], timeout=8)
    if rc2 == 0 and tree:
        res["parse_ok"] = True
        if re.search(r"^\s*Sh \(block\)", tree, re.M):
            res["markup"] = "mdoc"
        elif re.search(r"^\s*SH \(block\)", tree, re.M):
            res["markup"] = "man(7)"
        else:
            res["markup"] = "unknown"
        lines = tree.splitlines()
        det = parse_tree_detail(tree)
        res["sections"] = det["sections"]
        res["n_heads"] = len(det["sections"])
        res["fl_total"] = det["fl_total"]
        res["opt_items"] = det["opt_items"]
        res["opt_items_with_desc"] = det["opt_items_with_desc"]
        res["opt_flags"] = det["opt_flags"]
        res["opt_shorts"] = det["opt_shorts"]
        res["layouts"] = det["layouts"]
        tt = tree.replace("\\-", "-")
        ml = sorted(set(FLAG_LONG.findall(tt)))
        res["longs"] = ml[:400]
        res["n_long_tokens"] = len(ml)
    # markdown render (extends annex V146: Darwin mandoc rejects -Tmarkdown for man(7))
    rc3, md, md_err, _, _ = run(["mandoc", "-T", "markdown", path], timeout=8)
    res["md_rc"] = rc3
    res["md_ok"] = rc3 == 0 and bool(md.strip())
    res["md_err"] = (md_err.strip().splitlines() or [""])[0][:120]
    if res["md_ok"]:
        mdsecs = [m.group(1).strip() for line in md.splitlines()
                  if (m := re.match(r"^#\s+([A-Z][A-Z /-]{1,40})\s*$", line))]
        res["md_sections"] = mdsecs
    return res


def help_probe(name, path, nonet_profile, empty_cwd):
    env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "HOME": "/nonexistent", "LC_ALL": "C",
           "TERM": "dumb", "USER": "nobody", "TMPDIR": str(SCRATCH)}
    res = {"ran": False, "rc": None, "timed_out": False, "ms": None, "bytes": 0, "text_file": None}
    rc, out, err, to, ms = run([path, "--help"], timeout=HELP_WALL_S, env=env, cwd=empty_cwd,
                               sandbox=nonet_profile)
    text = out if out.strip() else err
    if not text.strip() and err.strip():
        text = err
    res.update(ran=True, rc=rc, timed_out=to, ms=ms, bytes=len(text.encode()))
    HELPDIR.mkdir(parents=True, exist_ok=True)
    tf = HELPDIR / f"{name}.txt"
    tf.write_text(text)
    res["text_file"] = str(tf.relative_to(DATA))
    res["_text"] = text
    return res


# ---------------------------------------------------------------- --help analysis
OPT_LINE = re.compile(r"^(?P<indent>[ \t]{1,14})(?P<rest>-(?!-)[A-Za-z0-9?].*|--[A-Za-z0-9][^\s]*.*)$")


def parse_help(text):
    """Return features + option entries from --help text."""
    lines = text.splitlines()
    low = text.lower()
    f = {}
    f["has_usage"] = bool(re.search(r"^\s*usage:", text, re.M | re.I))
    f["usage_capital"] = bool(re.search(r"^\s*Usage:", text, re.M))
    f["has_options_header"] = bool(re.search(r"^\s*(OPTIONS|Options|options:|Flags:|Global Options:)\s*$", text, re.M))
    f["argparse_markers"] = bool(re.search(r"^\s*(options|optional arguments):\s*$", text, re.M))
    f["has_subcommands"] = bool(re.search(r"^\s*(Available Commands|Commands|COMMANDS|SUBCOMMANDS|Subcommands|SUBCOMMANDS:)\s*:?\s*$", text, re.M))
    f["gnu_prog_lower"] = bool(re.search(r"Usage: \S+ \[OPTIONS\]", text))
    f["hex_short_cluster"] = bool(re.search(r"usage: \S+ \[-[a-z]{2,}", text.lower()))

    entries = []
    i = 0
    while i < len(lines):
        line = lines[i]
        m = OPT_LINE.match(line)
        if not m:
            i += 1
            continue
        rest = m.group("rest")
        # split spec from description: first run of 2+ spaces or a tab
        parts = re.split(r"(?:  +|\t+)", rest, maxsplit=1)
        spec = parts[0].strip()
        desc = parts[1].strip() if len(parts) > 1 else ""
        # wrapped description on a following, more-indented non-option line
        if not desc and i + 1 < len(lines):
            nxt = lines[i + 1]
            if nxt.strip() and not OPT_LINE.match(nxt) and (len(nxt) - len(nxt.lstrip())) > len(m.group("indent")):
                desc = nxt.strip()
        longs = FLAG_LONG.findall(spec)
        shorts = [s for s in FLAG_SHORT.findall(spec) if s not in ("-",)]
        if not longs and not shorts:
            i += 1
            continue
        # a flag spec is short: bail on prose lines that merely start with '-'
        if len(spec) > 48:
            i += 1
            continue
        takes_value = bool(re.search(r"[=<\[]|\s[A-Z][A-Z0-9_]*(?:[,.\s]|$)", spec)) or bool(re.search(r"=\S", spec))
        entries.append({"spec": spec, "long": longs, "short": shorts, "desc": desc,
                        "takes_value": takes_value})
        i += 1

    uniq = {}
    for e in entries:
        for l in e["long"] or e["short"] or []:
            key = e["long"][0] if e["long"] else e["short"][0]
        key = e["long"][0] if e["long"] else (e["short"][0] if e["short"] else None)
        if key:
            uniq.setdefault(key, e)
    f["n_option_entries"] = len(entries)
    f["n_unique_option_keys"] = len(uniq)
    f["n_with_desc"] = sum(1 for e in entries if e["desc"].strip())
    f["n_bare"] = sum(1 for e in entries if not e["desc"].strip())
    f["n_takes_value"] = sum(1 for e in entries if e["takes_value"])
    f["n_long"] = len({l for e in entries for l in e["long"]})
    f["n_short"] = len({s for e in entries for s in e["short"]})
    f["long_flags"] = sorted({l for e in entries for l in e["long"]})
    f["has_env_section"] = bool(re.search(r"^\s*(ENVIRONMENT|Environment)\s*:?\s*$", text, re.M))
    f["has_examples_section"] = bool(re.search(r"^\s*(EXAMPLES|Examples)\s*:?\s*$", text, re.M))
    # command-table rows (gh "  auth:   desc", git "   clone   Clone a …", cobra/clap tables)
    cmd_rows = [l for l in lines if re.match(r"^\s{2,6}[a-z][a-z0-9_.-]*:?\s{2,}[A-Za-z(]", l)
                and not OPT_LINE.match(l)]
    f["n_command_rows"] = len(cmd_rows)
    f["has_command_table"] = len(cmd_rows) >= 4
    # flags recoverable from the usage/synopsis block alone (usage-only tools still name flags)
    um = re.search(r"^\s*usage:.*", text, re.M | re.I)
    usage_block = ""
    if um:
        tail = text[um.start():].splitlines()
        for l in tail[:8]:
            usage_block += l + "\n"
            if not l.strip():
                break
    f["n_usage_long"] = len(set(FLAG_LONG.findall(usage_block)))
    f["n_usage_short"] = len(set(FLAG_SHORT.findall(usage_block)))
    return f, entries


def classify(f, res):
    if not res.get("ran"):
        return "not-run"
    if res.get("timed_out") and res["bytes"] < 40:
        return "timeout"
    if res["bytes"] == 0:
        return "none"
    if f["n_option_entries"] == 0:
        if f["has_command_table"]:
            return "subcommand-list"
        if res["bytes"] < 600 and f["has_usage"]:
            return "usage-only"
        if not f["has_usage"] and res["rc"] not in (0, None) and res["bytes"] < 400:
            return "none"
        return "usage-only" if f["has_usage"] else "unstructured"
    if f["has_subcommands"] or f["has_command_table"]:
        return "subcommand-list"
    if f["usage_capital"] or f["argparse_markers"] or f["has_options_header"]:
        return "gnu"
    if f["hex_short_cluster"]:
        return "bsd"
    return "gnu" if f["n_with_desc"] >= max(1, f["n_option_entries"] // 2) else "bsd"


# ---------------------------------------------------------------- completions
def completion_probe(name):
    cands = {
        "fish": [f"/opt/homebrew/share/fish/vendor_completions.d/{name}.fish",
                 f"/opt/homebrew/share/fish/completions/{name}.fish",
                 f"/usr/local/share/fish/vendor_completions.d/{name}.fish",
                 f"/usr/share/fish/vendor_completions.d/{name}.fish"],
        "zsh": [f"/opt/homebrew/share/zsh/site-functions/_{name}",
                f"/usr/local/share/zsh/site-functions/_{name}",
                f"/usr/share/zsh/site-functions/_{name}"],
        "bash": [f"/opt/homebrew/etc/bash_completion.d/{name}",
                 f"/opt/homebrew/share/bash-completion/completions/{name}",
                 f"/usr/local/etc/bash_completion.d/{name}",
                 f"/usr/share/bash-completion/completions/{name}"],
    }
    found = {}
    for shell, paths in cands.items():
        for p in paths:
            if os.path.isfile(p):
                found[shell] = p
                break
    # /usr/share/zsh/<version>/functions/_<name>
    for p in pathlib.Path("/usr/share/zsh").glob("*/functions/_" + name):
        found.setdefault("zsh", str(p))
    return found


def fish_parse(path):
    """Parse a fish completion file: long -> {requires_arg, short, desc}."""
    out = {}
    try:
        txt = pathlib.Path(path).read_text(errors="replace")
    except OSError:
        return out
    for line in txt.splitlines():
        s = line.strip()
        if not s.startswith("complete") or " -l " not in line:
            continue
        longs = re.findall(r"-l\s+'?([A-Za-z0-9][A-Za-z0-9_.+-]*)'?", line)
        shorts = re.findall(r"(?:^|\s)-s\s+'?([A-Za-z0-9?])'?", line)
        req = bool(re.search(r"(?:^|\s)(?:-r|-x)(?:\s|$)", line))
        for l in longs:
            out.setdefault("--" + l, {"requires_arg": req, "short": shorts[0] if shorts else None})
    return out


def count_man_flags(path):
    rc, md, _, _, _ = run(["mandoc", "-T", "markdown", path], timeout=8)
    if rc != 0 or not md:
        return None
    longs = set(FLAG_LONG.findall(md))
    shorts = set(FLAG_SHORT.findall(md))
    return {"n_long_tokens": len(longs), "n_short_tokens": len(shorts),
            "long_sorted": sorted(longs)}


# ---------------------------------------------------------------- main
def probe():
    SCRATCH.mkdir(parents=True, exist_ok=True)
    empty = SCRATCH / "empty"
    if empty.exists():
        shutil.rmtree(empty)
    empty.mkdir(parents=True)
    prof = SCRATCH / "nonet.sb"
    prof.write_text("(version 1)(allow default)(deny network*)")

    keys, raw, by_dir = enumerate_pool()
    names = sorted(keys)
    rnd = random.Random(SEED)
    sample = rnd.sample(names, SAMPLE_N)
    sample.sort()

    out = {
        "meta": {
            "item": "R-IMPL-12", "probe": "R12-census", "ts": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
            "host": "macOS 27.3.1 (Darwin " + subprocess.run(["uname", "-r"], capture_output=True, text=True).stdout.strip() + ") arm64",
            "seed": SEED, "sample_n": SAMPLE_N, "dirs": DIRS, "denylist": sorted(DENY),
            "help_wall_s": HELP_WALL_S, "sandbox": "sandbox-exec (allow default)(deny network*)",
            "env": "PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME=/nonexistent LC_ALL=C TERM=dumb",
            "dedupe": "by realpath; representative name = shortest then alphabetical",
            "mandoc": subprocess.run(["mandoc", "-V"], capture_output=True, text=True).stdout.strip().splitlines()[-1:],
        },
        "pool": {"raw_executables": sum(by_dir.values()), "by_dir": by_dir,
                 "unique_realpaths": len(keys),
                 "tier_split": {"T0": sum(1 for k in keys.values() if k["tier"] == "T0"),
                                "T1": sum(1 for k in keys.values() if k["tier"] == "T1")},
                 "denylisted_in_pool": sorted(n for n in keys if n in DENY)},
        "sample": [], "baseline": [],
    }

    def probe_one(name, path, tier, dirs):
        rec = {"name": name, "path": path, "tier": tier, "dirs": dirs}
        rec["denylisted"] = name in DENY
        if rec["denylisted"]:
            rec["probe"] = "skipped-denylist"
            return rec
        rec["man"] = man_probe(name)
        h = help_probe(name, path, prof, empty)
        text = h.pop("_text")
        feats, entries = parse_help(text)
        h["fmt"] = classify(feats, h)
        h["features"] = feats
        rec["help"] = h
        if rec["man"]["found"]:
            mm = set(rec["man"].get("longs", []))
            hm = set(feats.get("long_flags", []))
            rec["crosscheck_man"] = {
                "help_long": len(hm), "man_long": len(mm), "common": len(hm & mm),
                "help_only": sorted(hm - mm)[:40], "man_only": sorted(mm - hm)[:60],
            }
        rec["completions"] = completion_probe(name)
        if "fish" in rec["completions"]:
            fish = fish_parse(rec["completions"]["fish"])
            rec["fish"] = {"n_long": len(fish),
                           "longs": sorted(fish)[:400]}
            hf = {e["long"][0]: e for e in entries if e["long"]}
            hmap = {}
            for e in entries:
                if e["long"]:
                    hmap[e["long"][0]] = e
            common = sorted(set(hmap) & set(fish))
            dis = [fl for fl in common if bool(hmap[fl]["takes_value"]) != bool(fish[fl]["requires_arg"])]
            rec["crosscheck_fish"] = {
                "help_long": len(hmap), "fish_long": len(fish), "common": len(common),
                "help_only": sorted(set(hmap) - set(fish))[:50],
                "fish_only": sorted(set(fish) - set(hmap))[:50],
                "takes_value_disagreements": dis[:50],
                "n_disagreements": len(dis),
            }
        rec["probe"] = "ok"
        return rec

    for name in sample:
        k = keys[name]
        out["sample"].append(probe_one(name, k["realpath"], k["tier"], k["dirs"]))
        print("sample", len(out["sample"]), name, flush=True)

    for name in BASELINE:
        present = shutil.which(name) or (keys.get(name, {}) or {}).get("realpath")
        if not present:
            out["baseline"].append({"name": name, "present": False})
            continue
        rec = probe_one(name, os.path.realpath(present), keys.get(name, {}).get("tier", "?"),
                        keys.get(name, {}).get("dirs", []))
        rec["present"] = True
        out["baseline"].append(rec)
        print("baseline", name, flush=True)

    OUT.write_text(json.dumps(out, indent=1))
    print("wrote", OUT, OUT.stat().st_size)


def wilson(k, n, z=1.96):
    if n == 0:
        return (None, None)
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * ((p * (1 - p) / n + z * z / (4 * n * n)) ** 0.5) / d
    return (round(max(0, c - h), 3), round(min(1, c + h), 3))


def rates():
    d = json.loads(OUT.read_text())
    for group in ("sample", "baseline"):
        rows = [r for r in d[group] if r.get("probe") == "ok"]
        n = len(rows)
        print(f"### {group} n={n} (of {len(d[group])})")
        A = [r for r in rows if r["help"]["features"]["n_option_entries"] >= 1]
        B = [r for r in A if r["man"]["found"]]
        C = [r for r in A if r["completions"]]
        D = [r for r in A if r["man"]["found"] and r["completions"]]
        E = [r for r in rows if r["man"]["found"] or r["completions"]]
        F = [r for r in rows if r["man"]["found"] and r["completions"]]
        for label, s in (("A help-opt", A), ("B A+man", B), ("C A+comp", C), ("D A+man+comp", D),
                         ("E man|comp", E), ("F man&comp", F)):
            print(f"  {label:<14} {len(s):3d}/{n}  {len(s)/n:.3f}  wilson95={wilson(len(s), n)}  {[r['name'] for r in s]}")
        # flags
        tot_help = tot_man = tot_common = 0
        for r in rows:
            cc = r.get("crosscheck_man")
            if cc and (cc["help_long"] or cc["man_long"]):
                tot_help += cc["help_long"]; tot_man += cc["man_long"]; tot_common += cc["common"]
        print(f"  man xcheck: help_long={tot_help} man_long={tot_man} common={tot_common} "
              f"help_prec={tot_common/max(1,tot_help):.3f} man_recall_of_help={tot_common/max(1,tot_man):.3f}")
        tf = tc = td = 0; tdls = 0
        for r in rows:
            cc = r.get("crosscheck_fish")
            if cc:
                tf += cc["common"]; tc += cc["fish_long"]; td += cc["n_disagreements"]
                tdls += len(cc["fish_only"])
        print(f"  fish xcheck: common={tf} fish_long={tc} takes_value_dis={td} fish_only={tdls} "
              f"tools={[r['name'] for r in rows if r.get('crosscheck_fish')]}")
        print("  fmt:", {k: sum(1 for r in rows if r["help"]["fmt"] == k) for k in
                         sorted({r["help"]["fmt"] for r in rows})})
        print("  man found:", sum(1 for r in rows if r["man"]["found"]),
              "sections mean:", round(sum(len(r["man"].get("sections", [])) for r in rows) / n, 2))
        mi = sum(r["man"].get("opt_items", 0) for r in rows)
        mw = sum(r["man"].get("opt_items_with_desc", 0) for r in rows)
        print("  man opt items:", mi, "with desc:", mw,
              f"({mw/max(1,mi):.3f})", "tools with items:", sum(1 for r in rows if r["man"].get("opt_items", 0)))
        uo = [r for r in rows if r["help"]["fmt"] in ("usage-only", "none", "unstructured")]
        print("  no structured help:", len(uo), "| of those with man opt items:",
              [(r["name"], r["man"].get("opt_items", 0)) for r in uo if r["man"].get("opt_items", 0)])
        print("  man opt items per tool:",
              [(r["name"], r["man"].get("opt_items", 0)) for r in rows if r["man"].get("opt_items", 0)])
        from collections import Counter
        lay = Counter()
        for r in rows:
            for k, v in (r["man"].get("layouts") or {}).items():
                lay[k] += v
        print("  man layouts:", dict(lay))
        print("  man layout per tool:", [(r["name"], r["man"].get("layouts")) for r in rows
                                          if r["man"].get("layouts")])
        print("  man pages with 0 opt items:", [r["name"] for r in rows
                                                 if r["man"]["found"] and not r["man"].get("opt_items")])


def repeat(n):
    d = json.loads(OUT.read_text())
    prof = SCRATCH / "nonet.sb"
    empty = SCRATCH / "empty"
    res = {}
    for r in d["sample"]:
        if r.get("probe") != "ok":
            continue
        runs = []
        for _ in range(n):
            h = help_probe(r["name"], r["path"], prof, empty)
            h.pop("_text", None)
            runs.append({"timed_out": h["timed_out"], "rc": h["rc"], "ms": h["ms"], "bytes": h["bytes"]})
        res[r["name"]] = runs
    d["repeat"] = {"n": n, "runs": res}
    OUT.write_text(json.dumps(d, indent=1))
    for name, runs in res.items():
        to = [x["timed_out"] for x in runs]
        if any(to) and not all(to):
            print("flaky", name, to, [x["ms"] for x in runs])
        elif all(to):
            print("always-timeout", name, [x["ms"] for x in runs])
    n_to = sum(1 for runs in res.values() if all(x["timed_out"] for x in runs))
    any_to = sum(1 for runs in res.values() if any(x["timed_out"] for x in runs))
    print("always timeout:", n_to, "any timeout:", any_to, "of", len(res))
    ms = sorted(x["ms"] for runs in res.values() for x in runs if not x["timed_out"])
    print("ms p50/p90/max:", ms[len(ms) // 2], ms[int(len(ms) * 0.9)], ms[-1], "n:", len(ms))


def union():
    d = json.loads(OUT.read_text())
    for group in ("sample", "baseline"):
        rows = [r for r in d[group] if r.get("probe") == "ok"]
        print(f"### {group}")
        tot = {}
        for r in rows:
            h = set(r["help"]["features"].get("long_flags", []))
            m = set(r["man"].get("opt_flags", []) or [])
            f = set()
            if "fish" in r["completions"]:
                # re-read fish longs recorded in the json
                f = set(r.get("fish", {}).get("longs", []))
            u = h | m | f
            if not u:
                continue
            only_h, only_m, only_f = h - m - f, m - h - f, f - h - m
            print(f"  {r['name']:<14} |H|={len(h):<4}|M|={len(m):<4}|F|={len(f):<4}|U|={len(u):<4}"
                  f" H/U={len(h)/len(u):.2f} M/U={len(m)/len(u):.2f} F/U={len(f)/len(u):.2f}"
                  f" onlyH={len(only_h):<3} onlyM={len(only_m):<3} onlyF={len(only_f):<3}")
            for k, v in (("H", len(h)), ("M", len(m)), ("F", len(f)), ("U", len(u)),
                         ("onlyH", len(only_h)), ("onlyM", len(only_m)), ("onlyF", len(only_f))):
                tot[k] = tot.get(k, 0) + v
            tot["tools"] = tot.get("tools", 0) + 1
        print("  TOTAL", tot)
        # union of any option source
        any_src = [r for r in rows if (r["help"]["features"]["n_option_entries"] > 0
                                       or r["man"].get("opt_items", 0) > 0 or r["completions"])]
        print("  any option source:", len(any_src), "/", len(rows),
              [r["name"] for r in any_src][:50])


def summarize():
    d = json.loads(OUT.read_text())
    from collections import Counter
    s = d["sample"]
    n = len(s)
    ran = [r for r in s if r.get("probe") == "ok"]
    print("pool:", d["pool"]["unique_realpaths"], "unique; raw", d["pool"]["raw_executables"],
          d["pool"]["by_dir"], d["pool"]["tier_split"])
    print("denylisted in pool:", len(d["pool"]["denylisted_in_pool"]), d["pool"]["denylisted_in_pool"])
    mf = [r for r in ran if r["man"]["found"]]
    print("man found:", len(mf), "/", n, "| parse_ok:", sum(1 for r in mf if r["man"]["parse_ok"]),
          "| md_ok:", sum(1 for r in mf if r["man"].get("md_ok")),
          "| md_badarg:", sum(1 for r in mf if r["man"].get("md_rc") == 5))
    print("man markup:", Counter(r["man"]["markup"] for r in mf))
    print("man md_ok by markup:", {k: (sum(1 for r in mf if r["man"]["markup"] == k and r["man"].get("md_ok")),
                                     sum(1 for r in mf if r["man"]["markup"] == k)) for k in ("mdoc", "man(7)")})
    secs = Counter()
    for r in mf:
        for x in r["man"].get("sections", []):
            secs[x] += 1
    for k, v in secs.most_common(14):
        print(f"   sec {k:<14} {v}")
    print("man pages with OPTIONS:", sum(1 for r in mf if "OPTIONS" in r["man"].get("sections", [])))
    print("help fmt:", Counter(r["help"]["fmt"] for r in ran))
    print("help fmt x tier:", Counter((r["tier"], r["help"]["fmt"]) for r in ran).most_common())
    to = [r["name"] for r in ran if r["help"]["timed_out"]]
    print("help timeouts:", len(to), to)
    print("help rc dist:", Counter(r["help"]["rc"] for r in ran).most_common())
    opts = [r["help"]["features"]["n_option_entries"] for r in ran]
    print("option entries total:", sum(opts), "tools with >0:", sum(1 for o in opts if o), "max:", max(opts))
    print("with desc:", sum(r["help"]["features"]["n_with_desc"] for r in ran),
          "bare:", sum(r["help"]["features"]["n_bare"] for r in ran))
    print("completions:", {k: sum(1 for r in ran if k in r["completions"]) for k in ("fish", "zsh", "bash")},
          "any:", sum(1 for r in ran if r["completions"]))
    print("crosscheck tools:", [r["name"] for r in ran if "crosscheck_fish" in r])
    tc = tp = td = td_flags = 0
    for r in ran:
        cc = r.get("crosscheck_fish")
        if cc:
            tc += cc["common"]; tp += cc["help_long"]; td += cc["n_disagreements"]
            td_flags += len(cc["fish_only"])
    print("crosscheck common flags:", tc, "help longs:", tp, "takes_value disagreements:", td,
          "fish_only flags (help missed):", td_flags)
    print("--- baseline ---")
    for r in d["baseline"]:
        if not r.get("present"):
            print(f"{r['name']:<12} ABSENT")
            continue
        h = r["help"]; f = h["features"]; m = r["man"]
        print(f"{r['name']:<12} tier={r['tier']} man={'Y' if m['found'] else '-'} sec={len(m.get('sections', [])):<2} "
              f"fmt={h['fmt']:<14} rc={str(h['rc']):<4} to={str(h['timed_out'])[0]} opt={f['n_option_entries']:<4} "
              f"desc={f['n_with_desc']:<4} bare={f['n_bare']:<3} sub={str(f['has_subcommands'])[0]} "
              f"comp={''.join(k[0] for k in r['completions']) or '-'}")


def show(names):
    d = json.loads(OUT.read_text())
    for nm in names:
        for r in d["sample"] + d["baseline"]:
            if r.get("name") == nm:
                print("=" * 20, nm)
                print(json.dumps({k: v for k, v in r.items() if k not in ("help",)},
                                 indent=1, default=str)[:2500])
                f = r.get("help", {}).get("features", {})
                print("help:", {k: v for k, v in f.items() if k != "long_flags"})
                print("rc", r.get("help", {}).get("rc"), "bytes", r.get("help", {}).get("bytes"),
                      "timed_out", r.get("help", {}).get("timed_out"))
                cc = r.get("crosscheck_fish")
                if cc:
                    print("fish_only:", cc["fish_only"])
                    print("help_only_fish:", cc["help_only"])
                    print("disagreements:", cc["takes_value_disagreements"])
                cm = r.get("crosscheck_man")
                if cm:
                    print("man_only:", cm["man_only"][:30])
                    print("help_only_man:", cm["help_only"][:20])


def table():
    d = json.loads(OUT.read_text())
    for r in d["sample"]:
        if r.get("probe") != "ok":
            print(f"{r['name']:<28} SKIP {r.get('probe')}")
            continue
        m, h = r["man"], r["help"]
        f = h["features"]
        secs = ",".join(s[:4] for s in m.get("sections", []))
        print(f"{r['name']:<28} {r['tier']} man={'Y' if m['found'] else '-'} "
              f"sec={len(m.get('sections', [])):<2} hfmt={h['fmt']:<15} rc={str(h['rc']):<4} "
              f"to={str(h['timed_out']):<5} b={h['bytes']:<5} opt={f['n_option_entries']:<4} "
              f"desc={f['n_with_desc']:<4} bare={f['n_bare']:<3} sub={str(f['has_subcommands'])[0]} "
              f"comp={''.join(k[0] for k in r['completions']) or '-'} | {secs}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--summarize", action="store_true")
    ap.add_argument("--table", action="store_true")
    ap.add_argument("--show", nargs="+")
    ap.add_argument("--rates", action="store_true")
    ap.add_argument("--repeat", type=int, metavar="N")
    ap.add_argument("--union", action="store_true")
    a = ap.parse_args()
    if a.summarize:
        summarize()
    elif a.table:
        table()
    elif a.rates:
        rates()
    elif a.union:
        union()
    elif a.repeat:
        repeat(a.repeat)
    elif a.show:
        show(a.show)
    else:
        probe()
