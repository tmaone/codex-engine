"""R-PROG-3 probe — which documentation sources the host carries, and how complete they are.

Read-only census of documentation trees plus cross-checks (man coverage by basename per section,
whatis/apropos coverage, package-metadata descriptions, completion files, language-tool docs).
Writes PROG-r3-docsources.json.
"""
import json, os, re, subprocess, time

OUT = {}
def sh(cmd, t=60):
    try:
        p = subprocess.run(cmd, shell=True, capture_output=True, timeout=t)
        return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return -1, "", "timeout"

# --- man tree -------------------------------------------------------------------------------
man = {}
if os.path.isdir("/usr/share/man"):
    for sec in sorted(os.listdir("/usr/share/man")):
        p = os.path.join("/usr/share/man", sec)
        if os.path.isdir(p):
            fs = [f for f in os.listdir(p) if not f.startswith(".")]
            man[sec] = {"files": len(fs), "gz": sum(f.endswith(".gz") for f in fs)}
OUT["man_sections"] = man
OUT["man_total_files"] = sum(v["files"] for v in man.values())
OUT["man_total_gz"] = sum(v["gz"] for v in man.values())

# man pages by basename (strip section suffix) — full index for coverage math
man_names = {}
for sec in man:
    for f in os.listdir(os.path.join("/usr/share/man", sec)):
        base = re.sub(r"\.(gz|bz2|xz|zst)$", "", f)
        name = re.sub(r"\.[0-9][a-z0-9]*$", "", base)
        man_names.setdefault(name, set()).add(sec)
OUT["man_unique_names"] = len(man_names)

# --- program surface (the pilot's four dirs) -------------------------------------------------
DIRS = ["/bin", "/usr/bin", "/sbin", "/usr/sbin"]
bins = {}
for d in DIRS:
    for e in os.listdir(d):
        p = os.path.join(d, e)
        if os.path.isfile(p) and os.access(p, os.X_OK):
            bins.setdefault(e, d)
OUT["programs"] = {"count": len(bins), "with_man_by_basename": sum(1 for b in bins if b in man_names)}
OUT["man_only_no_program"] = len([n for n in man_names if n not in bins])
# per-section coverage of the program set
sec_cov = {}
for b in bins:
    for s in man_names.get(b, ()):
        sec_cov[s] = sec_cov.get(s, 0) + 1
OUT["programs_with_man_per_section"] = sec_cov

# --- other doc trees -------------------------------------------------------------------------
def count(d):
    if not os.path.isdir(d):
        return None
    n = 0
    for root, dirs, files in os.walk(d):
        n += len(files)
    return n

trees = ["/usr/share/doc", "/usr/share/help", "/usr/share/info", "/usr/share/doc/HTML",
         "/usr/share/bash-completion", "/usr/share/bash-completion/completions",
         "/usr/share/zsh", "/usr/share/zsh/site-functions", "/usr/share/fish",
         "/usr/share/fish/completions", "/opt/homebrew/share/doc", "/opt/homebrew/share/man",
         "/opt/homebrew/completions", "/opt/homebrew/share/zsh",
         "/usr/local/share/man", "/usr/local/share/doc", "/usr/share/gtk-doc",
         "/Applications/Xcode.app/Contents/Developer/usr/share/man",
         "/Library/Developer/CommandLineTools/SDKs"]
OUT["trees"] = {t: count(t) for t in trees}
OUT["trees_exist"] = {t: os.path.isdir(t) for t in trees}

# what /usr/share/doc contains on macOS (extensions + top-10 names)
if os.path.isdir("/usr/share/doc"):
    exts, names = {}, []
    for root, dirs, files in os.walk("/usr/share/doc"):
        for f in files:
            names.append(os.path.join(root, f).replace("/usr/share/doc/", ""))
            e = os.path.splitext(f)[1] or "(none)"
            exts[e] = exts.get(e, 0) + 1
    OUT["share_doc_exts"] = dict(sorted(exts.items(), key=lambda kv: -kv[1])[:15])
    OUT["share_doc_sample"] = sorted(names)[:40]

# --- whatis / apropos ------------------------------------------------------------------------
rc, out, err = sh("man -k . 2>/dev/null | wc -l")
OUT["apropos_entries"] = int(out.strip() or 0)
rc, out, err = sh("ls -la /usr/share/man/mandoc.db /var/db/man.d/bundle 2>&1; mandoc_mandocdb -n 2>&1 | head -2")
OUT["mandoc_db"] = out.strip()[:400]

# --- package metadata descriptions (brew) ----------------------------------------------------
rc, out, err = sh("HOMEBREW_NO_AUTO_UPDATE=1 brew list --formula 2>/dev/null | wc -l", 120)
OUT["brew_formula_count"] = int(out.strip() or 0)
rc, out, err = sh("HOMEBREW_NO_AUTO_UPDATE=1 brew info --json=v2 --formula $(HOMEBREW_NO_AUTO_UPDATE=1 brew list --formula 2>/dev/null | head -60) 2>/dev/null | python3 -c 'import json,sys; d=json.load(sys.stdin)[\"formulae\"]; print(json.dumps({\"n\":len(d),\"with_desc\":sum(1 for f in d if f.get(\"desc\")),\"desc_lens\":[len(f.get(\"desc\") or \"\") for f in d][:60],\"with_caveats\":sum(1 for f in d if f.get(\"caveats\"))}))'", 180)
OUT["brew_desc_sample"] = out.strip()[:600]

# --- language-tool docs ----------------------------------------------------------------------
langs = {}
for tool in ["perldoc", "ri", "pydoc3", "pydoc", "gem", "go", "cargo", "rustdoc", "javadoc", "manpath", "info", "mandoc", "apropos", "whatis", "col", "groff", "nroff", "tbl", "eqn"]:
    rc, out, err = sh(f"command -v {tool}")
    langs[tool] = out.strip() or None
OUT["tools"] = langs
rc, out, err = sh("perldoc -l strict 2>&1 | head -2; echo ---; perldoc -l File::Path 2>&1 | head -2; echo ---; ri --list-doc-dirs 2>&1 | head -3")
OUT["perldoc_probe"] = out.strip()[:500]

# --- man page coverage of the homebrew surface ------------------------------------------------
hb = "/opt/homebrew/bin"
if os.path.isdir(hb):
    hbn = [e for e in os.listdir(hb) if os.path.isfile(os.path.join(hb, e)) and not e.startswith(".")]
    rc, out, err = sh("manpath 2>/dev/null | tr ':' '\\n'")
    mp = [l for l in out.split("\n") if l]
    hbman = {}
    for d in mp:
        if d.startswith("/opt/homebrew") and os.path.isdir(d):
            for sec in os.listdir(d):
                sp = os.path.join(d, sec)
                if os.path.isdir(sp):
                    for f in os.listdir(sp):
                        b = re.sub(r"\.(gz|bz2)$", "", f)
                        hbman.setdefault(re.sub(r"\.[0-9][a-z0-9]*$", "", b), set()).add(sec)
    OUT["homebrew"] = {"bins": len(hbn), "man_unique": len(hbman),
                       "bins_with_man": sum(1 for b in hbn if b in hbman),
                       "manpath_dirs": len(mp)}
OUT["manpath"] = mp

OUT["ts"] = time.strftime("%Y-%m-%dT%H:%M:%S")
dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r3-docsources.json")
with open(dest, "w") as fh:
    json.dump(OUT, fh, indent=1)
print(json.dumps({k: v for k, v in OUT.items() if k not in ("manpath", "share_doc_sample", "brew_desc_sample", "perldoc_probe", "mandoc_db")}, indent=1)[:4000])
print("--- share_doc_exts", OUT.get("share_doc_exts"))
print("--- brew", OUT.get("brew_desc_sample")[:300])
print("--- perldoc", OUT.get("perldoc_probe")[:200])
