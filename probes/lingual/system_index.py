#!/usr/bin/env python3
"""System-level lingual index: what system documentation exists without a card.

Scans data/programs/<snapshot>/os/{man,info,docs,descriptions} for the pages that
describe configuration *formats* (man 5) and system tools (man 8 / man 1), extracts
the NAME description of the key pages per family, and builds a knob index:
path / env var / kernel setting / defaults domain -> the doc (page, section, text)
that describes it, or `documented: false`.

Writes docs/2-research/data/program-surface/LINGUAL-system.json.
"""
import argparse
import glob
import gzip
import json
import os
import re
import time

SEC_RX = re.compile(r"^\.Sh\s+(.*)$|^\.SH\s+\"?([A-Z][A-Z ]+)\"?", re.M)
NAME_RX = re.compile(r"\.SH\s+\"?NAME\"?\s*\n(.*?)(?=\n\.SH|\Z)", re.S | re.I)

# key man 5 pages per family (macOS names without suffix, Linux names)
MAC_KEYS = ["launchd.plist", "launchd.conf", "ssh_config", "sshd_config", "sudoers", "hosts",
            "fstab", "sysctl.conf", "resolv.conf", "passwd", "master.passwd", "group",
            "shells", "services", "protocols", "networks", "crontab", "exports", "aliases",
            "asl.conf", "syslog.conf", "newsyslog.conf", "pam.conf",
            "synthetic.conf", "auto_master", "autofs.conf", "ttys", "pf.conf", "sudo.conf",
            "nologin", "motd", "os_log", "snmpd.conf", "ntp.conf", "gettytab", "krb5.conf",
            "xpcservice.plist", "com.apple.Boot.plist", "man.conf", "substitutions.conf"]
LIN_KEYS = ["systemd.unit", "systemd.exec", "systemd.service", "systemd.timer",
            "systemd.socket", "systemd.mount", "systemd.resource-control", "systemd.kill",
            "systemd.preset", "journald.conf", "systemd-journald", "logind.conf",
            "systemd-sleep.conf", "sshd_config", "ssh_config", "sudoers", "sudo.conf",
            "hosts", "hostname", "fstab", "sysctl.conf", "sysctl.d", "resolv.conf",
            "nsswitch.conf", "passwd", "shadow", "group", "gshadow", "shells", "services",
            "protocols", "networks", "crontab", "exports", "os-release", "machine-id",
            "locale.conf", "vconsole.conf", "local.conf", "login.defs", "limits.conf",
            "securetty", "nologin", "pam.conf", "pam_env.conf", "modules-load.d",
            "tmpfiles.d", "sysusers.d", "binfmt.d", "environment.d", "tmpfs", "localtime",
            "timezone", "manpath", "nss", "filesystems", "ld.so.conf", "locale", "motd",
            "issue", "modules", "update-motd"]

# knob index: (knob, kind, per-family doc page). `null` page = no format page in the corpus.
KNOBS = [
    # identity / account databases
    ("/etc/passwd", "file", {"*": "passwd(5)"}),
    ("/etc/group", "file", {"*": "group(5)"}),
    ("/etc/shells", "file", {"*": "shells(5)"}),
    ("/etc/hosts", "file", {"*": "hosts(5)"}),
    ("/etc/services", "file", {"*": "services(5)"}),
    ("/etc/protocols", "file", {"*": "protocols(5)"}),
    ("/etc/networks", "file", {"*": "networks(5)"}),
    ("/etc/aliases", "file", {"macos": "aliases(5)", "linux": None}),
    ("/etc/motd", "file", {"*": "motd(5)"}),
    ("/etc/nologin", "file", {"*": "nologin(5)"}),
    ("/etc/fstab", "file", {"*": "fstab(5)"}),
    ("/etc/exports", "file", {"*": "exports(5)"}),
    ("/etc/crontab", "file", {"*": "crontab(5)"}),
    # ssh
    ("/etc/ssh/ssh_config", "file", {"macos": "ssh_config(5)", "linux": "ssh_config(5)"}),
    ("/etc/ssh/sshd_config", "file", {"macos": "sshd_config(5)", "linux": "sshd_config(5)"}),
    ("~/.ssh/config", "file", {"macos": "ssh_config(5)", "linux": "ssh_config(5)"}),
    # auth
    ("/etc/sudoers", "file", {"*": "sudoers(5)"}),
    ("/etc/sudoers.d", "dir", {"*": "sudoers(5)"}),
    ("/etc/sudo.conf", "file", {"*": "sudo.conf(5)"}),
    ("/etc/pam.conf", "file", {"*": "pam.conf(5)"}),
    # kernel
    ("/etc/sysctl.conf", "file", {"macos": "sysctl.conf(5)", "linux": "sysctl.conf(5)"}),
    ("/etc/sysctl.d", "dir", {"linux": "sysctl.d(5)", "macos": None}),
    ("kern.maxfiles", "kernel", {"macos": None}),
    ("iogpu.wired_limit_mb", "kernel", {"macos": None}),
    ("vm.swappiness", "kernel", {"linux": "proc_sys_vm(5)"}),
    ("net.ipv4.ip_forward", "kernel", {"linux": "proc_sys_net_ipv4(5)"}),
    ("kernel.sysrq", "kernel", {"linux": "proc_sys_kernel(5)"}),
    # name resolution
    ("/etc/resolv.conf", "file", {"*": "resolv.conf(5)"}),
    ("/etc/nsswitch.conf", "file", {"linux": "nsswitch.conf(5)", "macos": None}),
    # services: launchd (macOS) / systemd (Linux)
    ("/etc/launchd.conf", "file", {"macos": None}),
    ("~/Library/LaunchAgents/*.plist", "file", {"macos": "launchd.plist(5)"}),
    ("/Library/LaunchDaemons/*.plist", "file", {"macos": "launchd.plist(5)"}),
    ("/etc/systemd/system/*.service", "file", {"linux": "systemd.service(5)"}),
    ("/etc/systemd/system/*.timer", "file", {"linux": "systemd.timer(5)"}),
    ("/etc/systemd/system/*.conf", "drop-in", {"linux": "systemd.unit(5)"}),
    ("/etc/systemd/journald.conf", "file", {"linux": "journald.conf(5)"}),
    ("/etc/systemd/logind.conf", "file", {"linux": "logind.conf(5)"}),
    ("/etc/tmpfiles.d", "dir", {"linux": "tmpfiles.d(5)", "macos": None}),
    ("/etc/modules-load.d", "dir", {"linux": "modules-load.d(5)", "macos": None}),
    # localisation / time
    ("/etc/localtime", "file", {"*": "localtime(5)"}),
    ("/etc/locale.conf", "file", {"linux": "locale.conf(5)", "macos": None}),
    ("/etc/vconsole.conf", "file", {"linux": "vconsole.conf(5)", "macos": None}),
    ("/etc/os-release", "file", {"linux": "os-release(5)", "macos": None}),
    # logging
    ("/etc/asl.conf", "file", {"macos": "asl.conf(5)"}),
    ("/etc/syslog.conf", "file", {"macos": "syslog.conf(5)"}),
    ("/etc/newsyslog.conf", "file", {"macos": "newsyslog.conf(5)"}),
    # paths / loader
    ("/etc/paths", "file", {"macos": None}),
    ("/etc/paths.d", "dir", {"macos": None}),
    ("/etc/profile", "file", {"*": None}),
    ("/etc/profile.d", "dir", {"linux": None, "macos": None}),
    ("/etc/environment", "file", {"linux": None}),
    ("/etc/ld.so.conf.d", "dir", {"linux": "ld.so.conf(5)", "macos": None}),
    ("/etc/manpath.config", "file", {"linux": "manpath(5)", "macos": None}),
    ("/etc/security/limits.conf", "file", {"linux": "limits.conf(5)", "macos": None}),
    ("/etc/login.defs", "file", {"linux": "login.defs(5)", "macos": None}),
    ("/etc/securetty", "file", {"linux": "securetty(5)", "macos": None}),
    ("/etc/pf.conf", "file", {"macos": "pf.conf(5)"}),
    ("/etc/auto_master", "file", {"macos": "auto_master(5)"}),
    ("/etc/synthetic.conf", "file", {"macos": "synthetic.conf(5)"}),
    # env vars
    ("PATH", "env", {}), ("HOME", "env", {}), ("TMPDIR", "env", {}),
    ("SSH_AUTH_SOCK", "env", {}), ("DYLD_LIBRARY_PATH", "env", {}),
    ("DYLD_INSERT_LIBRARIES", "env", {}), ("LANG", "env", {}), ("LC_ALL", "env", {}),
    ("EDITOR", "env", {}), ("VISUAL", "env", {}), ("PAGER", "env", {}), ("TERM", "env", {}),
    ("XDG_CONFIG_HOME", "env", {}), ("SUDO_ASKPASS", "env", {}),
    ("http_proxy", "env", {}), ("MANPATH", "env", {}), ("CDPATH", "env", {}),
    ("PS1", "env", {}), ("IFS", "env", {}), ("MAIL", "env", {}),
    # defaults domains (macOS only; no file, T2 enumerator only)
    ("NSGlobalDomain (defaults -g)", "defaults", {"macos": None}),
    ("com.apple.dock", "defaults", {"macos": None}),
    ("com.apple.finder", "defaults", {"macos": None}),
]

# system tools that are cards (T2 enumerators + T1 tools)
SYS_TOOLS = {
    "macos": ["sysctl", "nvram", "csrutil", "spctl", "defaults", "plutil", "scutil", "launchctl",
              "systemsetup", "system_profiler", "diskutil", "networksetup", "pmset", "ioreg",
              "security", "dscacheutil", "hostname", "sw_vers", "softwareupdate", "path_helper",
              "manpath", "log", "spindump", "xattr", "installer", "dscl", "kextstat",
              "kmutil", "bless", "fdesetup", "sharing", "sysadminctl", "profiles"],
    "linux": ["sysctl", "systemctl", "journalctl", "systemd-analyze", "systemd-run", "hostnamectl",
              "localectl", "timedatectl", "loginctl", "udevadm", "modprobe", "syslogd",
              "dpkg", "apt", "apt-config", "rpm", "dnf", "pacman", "apk", "nixos-option",
              "update-ca-certificates", "update-alternatives", "ldconfig", "systemd-cat",
              "systemd-path", "systemd-tmpfiles", "systemd-sysusers", "resolvectl", "networkctl"],
}


def read_page(path):
    try:
        if path.endswith(".gz"):
            with gzip.open(path, "rt", errors="replace") as f:
                return f.read()
        if path.endswith(".bz2"):
            import bz2
            with bz2.open(path, "rt", errors="replace") as f:
                return f.read()
        with open(path, errors="replace") as f:
            return f.read()
    except Exception:
        return ""


def roff_text(s):
    s = re.sub(r"\\f[BIRP]|\\f\([A-Z]{2}|\\f\[[^]]*\]", "", s)
    s = s.replace("\\-", "-").replace("\\&", "").replace("\\~", " ").replace("\\ ", " ")
    s = re.sub(r"\\\(..|\\\[[^]]*\]", "", s)
    s = re.sub(r"^\.\w+ ?", "", s, flags=re.M)
    s = re.sub(r"\s+", " ", s)
    return s.strip()


def name_desc(text):
    m = NAME_RX.search(text)
    if not m:
        return None
    block = m.group(1)
    # mdoc: .Nd description
    nd = re.search(r"\.Nd\s+(.*)", block)
    if nd:
        return roff_text(nd.group(1)).strip() or None
    body = roff_text(block)
    # "name, name2 - description"
    parts = re.split(r"\s+-\s+", body, maxsplit=1)
    if len(parts) == 2:
        return parts[1].strip()
    return body.strip() or None


def sections(text):
    out = []
    for m in re.finditer(r"^\.SH\s+\"?([A-Za-z][A-Za-z ]+?)\"?\s*$", text, re.M):
        out.append(m.group(1).strip())
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--programs", default="data/programs")
    ap.add_argument("--cards", default="data/cards")
    ap.add_argument("--out", default="docs/2-research/data/program-surface/LINGUAL-system.json")
    args = ap.parse_args()

    fams = sorted(d for d in glob.glob(os.path.join(args.programs, "*")) if os.path.isdir(d))
    out = {"meta": {"generated": time.strftime("%Y-%m-%dT%H:%M:%S"),
                    "script": "probes/lingual/system_index.py",
                    "schema": "LINGUAL-system-v1", "round": "2-R43"},
           "families": {}, "macos_man5": [], "linux_key_pages": {}, "knobs": [], "sys_tools": {}}

    # ---- per family: section counts, key pages
    for famdir in fams:
        fam = os.path.basename(famdir)
        short = fam.split("-arm64")[0].split("-")[0]
        manroot = os.path.join(famdir, "os", "man")
        secs = {}
        for sec in ("man1", "man4", "man5", "man7", "man8"):
            p = os.path.join(manroot, sec)
            if os.path.isdir(p):
                secs[sec] = len([f for f in os.listdir(p) if os.path.isfile(os.path.join(p, f))])
        info = os.path.join(famdir, "os", "info")
        docs = os.path.join(famdir, "os", "docs")
        out["families"][fam] = {
            "short": short,
            "man_sections": secs,
            "info_files": sum(len(fs) for _, _, fs in os.walk(info)) if os.path.isdir(info) else 0,
            "doc_files": sum(len(fs) for _, _, fs in os.walk(docs)) if os.path.isdir(docs) else 0,
        }

    # ---- key page extraction: macOS (plain files) and Linux families (gz)
    def find_page(short, page, sec="man5"):
        famdirs = [d for d in fams if os.path.basename(d).startswith(short)]
        if not famdirs:
            return None
        d = os.path.join(famdirs[0], "os", "man", sec)
        if not os.path.isdir(d):
            return None
        for cand in (page + ".5", page + ".5.gz", page + ".5.bz2", page + ".gz"):
            p = os.path.join(d, cand)
            if os.path.exists(p):
                return p
        return None

    mac = [d for d in fams if "macos" in d][0]
    seen_pages = set()
    for page in MAC_KEYS:
        if page in seen_pages:
            continue
        seen_pages.add(page)
        p = find_page("macos", page)
        if not p:
            continue
        t = read_page(p)
        secs = sections(t)
        out["macos_man5"].append({
            "page": f"{page}(5)", "file": os.path.relpath(p, mac),
            "name_desc": name_desc(t), "sections": secs,
            "has_files": "FILES" in [s.upper() for s in secs],
            "has_environment": "ENVIRONMENT" in [s.upper() for s in secs],
            "has_examples": "EXAMPLES" in [s.upper() for s in secs],
            "words": len(t.split()),
        })

    for short in ("ubuntu", "debian", "fedora", "gentoo", "arch", "opensuse", "nixos", "alpine"):
        rows = []
        for page in LIN_KEYS:
            p = find_page(short, page)
            if p:
                t = read_page(p)
                rows.append({"page": f"{page}(5)", "name_desc": name_desc(t),
                             "words": len(t.split())})
        out["linux_key_pages"][short] = {"n_key_present": len(rows), "pages": rows}

    # ---- knobs
    card_names = {}
    for snap in glob.glob(os.path.join(args.cards, "*", "*")):
        n = os.path.basename(snap)
        card_names.setdefault(n, set())
    for key, val in SYS_TOOLS.items():
        present = []
        # a tool card exists if any snapshot of that family has <tool>/card.json
        if key == "macos":
            famdirs = [os.path.basename(d) for d in fams if "macos" in os.path.basename(d)]
        else:
            famdirs = [os.path.basename(d) for d in fams if "macos" not in os.path.basename(d)]
        for t in val:
            ok = any(os.path.exists(os.path.join(args.cards, fd, t, "card.json")) for fd in famdirs)
            present.append({"tool": t, "card": ok})
        out["sys_tools"][key] = {"n": len(val), "with_card": sum(1 for x in present if x["card"]),
                                 "tools": present}

    # env var documentation: search environ(7)-style pages + the card env records
    knobs_out = []
    for knob, kind, docmap in KNOBS:
        row = {"knob": knob, "kind": kind, "doc": {}}
        if docmap:
            expanded = {}
            for famshort, page in docmap.items():
                if famshort == "*":
                    expanded["macos"] = page
                    expanded["ubuntu"] = page
                elif famshort == "linux":
                    expanded["ubuntu"] = page
                else:
                    expanded[famshort] = page
            for fs, page in expanded.items():
                hit = None
                if page:
                    p = find_page(fs, page.split("(")[0])
                    if p:
                        t = read_page(p)
                        hit = {"page": page, "name_desc": name_desc(t)}
                row["doc"][fs] = hit
        row["documented"] = any(bool(x) for x in row["doc"].values())
        knobs_out.append(row)
    # for knobs with no man5 page and no card env record: is the literal name
    # mentioned in any man1/man8 program page of the corpus? (a T1 mention, not a format page)
    out["knobs"] = knobs_out
    pending = [row for row in out["knobs"] if not row["documented"]]
    if pending:
        for short in ("macos", "ubuntu"):
            famdirs = [d for d in fams if os.path.basename(d).startswith(short)]
            if not famdirs:
                continue
            famdir = famdirs[0]
            dirs = [os.path.join(famdir, "os", "man", s) for s in ("man1", "man8")]
            dirs += glob.glob(os.path.join(famdir, "programs", "*", "man", "man[18]"))
            found = {}
            for d in dirs:
                if not os.path.isdir(d):
                    continue
                for f in os.listdir(d):
                    p = os.path.join(d, f)
                    if not os.path.isfile(p):
                        continue
                    t = read_page(p)
                    for row in pending:
                        k = row["knob"]
                        needle = k if not k.startswith("NSGlobal") else "defaults"
                        if needle in t:
                            hits = found.setdefault(k, [])
                            if len(hits) < 3:
                                hits.append(f"{os.path.relpath(p, famdir)}")
            for row in pending:
                row.setdefault("named_in_program_pages", {})[short] = found.get(row["knob"], [])
        for row in pending:
            named = row.get("named_in_program_pages", {})
            row["documented"] = any(named.values())

    # env var doc: which program cards document each env var
    env_index = {}
    for p in glob.glob(os.path.join(args.cards, "*", "*", "fields", "env_vars.json")):
        try:
            rec = json.load(open(p))
        except Exception:
            continue
        val = rec.get("value") if isinstance(rec, dict) else None
        if not isinstance(val, list):
            val = rec if isinstance(rec, list) else []
        for e in val:
            n = e.get("name")
            if n:
                env_index.setdefault(n, []).append(os.path.basename(os.path.dirname(os.path.dirname(p))))
    out["env_documented_by_programs"] = {k: sorted(set(v))[:10] for k, v in sorted(env_index.items())
                                         if v}
    for row in out["knobs"]:
        if row["kind"] == "env":
            cards = sorted(set(env_index.get(row["knob"], [])))
            row["documented_by_cards"] = cards[:10]
            row["n_cards"] = len(cards)
            row["documented"] = bool(cards)
    out["env_n_documented"] = len(env_index)

    # man5 census: how many pages per family have a NAME description
    census = {}
    for famdir in fams:
        sec = os.path.join(famdir, "os", "man", "man5")
        files = [f for f in os.listdir(sec) if os.path.isfile(os.path.join(sec, f))] if os.path.isdir(sec) else []
        with_name = 0
        for f in files[:400]:
            if name_desc(read_page(os.path.join(sec, f))):
                with_name += 1
        census[os.path.basename(famdir)] = {"man5_files": len(files),
                                            "man5_with_name_sampled": min(len(files), 400),
                                            "man5_with_name": with_name}
    out["man5_census"] = census

    json.dump(out, open(args.out, "w"), indent=1)
    print("wrote", args.out, "families", len(out["families"]), "knobs", len(knobs_out))


if __name__ == "__main__":
    main()
