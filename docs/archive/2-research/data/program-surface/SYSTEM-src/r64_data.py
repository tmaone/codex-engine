import json, re, os, sys, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # 2-R65b: import the repo modules, never a scratch copy

import r64_enum_a, r64_enum_b, r64_enum_c, r64_enum_d, r64_classes, r64_corr

SCRATCH = "/Users/mds/.hermes/cache/scratch"
OUT = "/Users/mds/codex-engine/docs/2-research/data/program-surface"
REPORT = "/Users/mds/codex-engine/docs/2-research/2-R64-system-spectrum-taxonomy.md"
DOCS = "/Users/mds/codex-engine/data/docs"

FAMILIES = ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine", "macos"]
GROUPS = {
    "systemd": ["ubuntu", "debian", "fedora", "opensuse", "arch"],
    "nixos": ["nixos"],
    "openrc": ["gentoo", "alpine"],
    "macos": ["macos"],
}
FAM2GROUP = {f: g for g, fs in GROUPS.items() for f in fs}
# families whose per-class enumerator list is filtered by enumerator.families (2-R65b)
FILTER_FAMS = {"gentoo", "alpine", "nixos"}
FAMCODE = {
    "A": FAMILIES,
    "L": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine"],
    "S": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos"],
    "N": ["nixos"],
    "O": ["gentoo", "alpine"],
    "M": ["macos"],
    "D": ["ubuntu", "debian"],
    "R": ["fedora", "opensuse"],
    "P": ["arch"],
    "G": ["gentoo"],
    "B": ["alpine"],
    "K": ["ubuntu", "debian", "fedora", "opensuse", "arch"],
}
MODE_NAME = {"E": "enumerable", "A": "attributable", "O": "observable", "D": "derived", "X": "absent"}

# ------------------------------------------------------------------ enumerators
raw = r64_enum_a.E + r64_enum_b.E + r64_enum_c.E + r64_enum_d.E
ENUM = []
for i, x in enumerate(raw, 1):
    fams = FAMCODE[x["fam"]]
    if not fams:
        raise SystemExit("bad fam code " + str(x["fam"]))
    ENUM.append({
        "id": "E-%03d" % i,
        "cmd": x["cmd"],
        "package": x["pkg"],
        "man": x["man"],
        "sizes": x["sizes"],
        "mode": "enumerable",
        "fam_code": x["fam"],
        "families": fams,
        "root": bool(x["root"]),
        "notes": x["note"],
        "classes": [],
        "primary_class": None,
    })

BY_ID = {e["id"]: e for e in ENUM}

# ------------------------------------------------------------------ classes
CLASSES = r64_classes.C
GROUPS_BY_CLASS = {
    "init.services": "init & services", "init.config-layers": "init & services",
    "kernel.knobs": "kernel", "kernel.modules": "kernel", "kernel.interfaces": "kernel",
    "devices.inventory": "devices & hardware", "devices.udev": "devices & hardware", "devices.firmware": "devices & hardware",
    "storage.mounts": "storage & filesystems", "storage.block": "storage & filesystems", "storage.attributes": "storage & filesystems",
    "boot.chain": "boot chain", "boot.trust": "boot chain",
    "identity.accounts": "identity & auth", "identity.authn": "identity & auth", "identity.directory": "identity & auth", "identity.privilege": "identity & auth",
    "policy.mac": "policy & security", "policy.firewall": "policy & security", "policy.consent": "policy & security", "policy.audit-integrity": "policy & security",
    "network.interfaces": "network", "network.addressing": "network", "network.listeners": "network", "network.config-sources": "network",
    "runtime.processes": "runtime state", "runtime.limits": "runtime state", "runtime.sessions": "runtime state",
    "scheduling.jobs": "scheduling",
    "logging.config": "logging & diagnostics", "diagnostics.capture": "logging & diagnostics",
    "locale.time-input": "time, locale, input & environment", "env.defaults": "time, locale, input & environment",
    "registry.format": "format registries & declarative mechanisms", "registry.declarative": "format registries & declarative mechanisms", "registry.subsystems": "format registries & declarative mechanisms",
    "packages.installed": "packages, images & updates", "packages.sources": "packages, images & updates", "image.generations": "packages, images & updates", "update.channel": "packages, images & updates",
    "cloud.provisioning": "cloud provisioning", "crypto.trust": "crypto & trust",
    "virt.containers": "containers & virtualisation", "virt.machines": "containers & virtualisation",
    "power.policy": "power",
    "macos.defaults": "macOS surface", "macos.ioreg-profile": "macOS surface", "macos.mdm": "macOS surface", "macos.platform-tools": "macOS surface",
    "policy.posture": "derived & observable", "behavior.dynamic": "derived & observable",
}
for c in CLASSES:
    if c["id"] not in GROUPS_BY_CLASS:
        raise SystemExit("no group for " + c["id"])
    c["group"] = GROUPS_BY_CLASS[c["id"]]
for c in CLASSES:
    c["enumerators_group"] = {}
    c["enumerators_family"] = {}
    c["mode_by_family"] = {}
    for fam in FAMILIES:
        g = FAM2GROUP[fam]
        c["mode_by_family"][fam] = MODE_NAME[c["mode"][g]]
    for g in GROUPS:
        hits = []
        for e in ENUM:
            cmd = e["cmd"].lower()
            if g == "macos" and "macos" not in e["families"]:
                continue
            if g != "macos" and "macos" in e["families"] and len(e["families"]) == 1:
                continue
            for k in c["keys"]:
                if k.lower() in cmd:
                    hits.append(e["id"])
                    if c["id"] not in e["classes"]:
                        e["classes"].append(c["id"])
                    # primary class = longest matched key
                    if len(k) > e.get("_best", -1):
                        e["_best"] = len(k)
                        e["primary_class"] = c["id"]
                    break
        c["enumerators_group"][g] = sorted(set(hits))
        for fam in GROUPS[g]:
            if fam in FILTER_FAMS:
                # 2-R65b: the openrc + nixos families get family-filtered lists — an enumerator
                # is listed for a family only when its `families` contains that family.
                c["enumerators_family"][fam] = sorted(i for i in set(hits) if fam in BY_ID[i]["families"])
            else:
                # the systemd-Linux + macOS families keep the 2-R64 group-union list: 2-R65a ran
                # and stored ubuntu-26.04 against it (cross-family entries there are recorded
                # residue).  Frozen below so the batch-b catalogue edits cannot drift it; a
                # filtered list for these five needs a re-probe of the 5 systemd VMs (batch c).
                c["enumerators_family"][fam] = sorted(set(hits))

# ---- freeze the 2-R65a mapping for the non-filtered families (systemd-Linux + macOS):
# the 2-R64 key list and the 2-R64 enumerator set (E-001..E-448) only.  BATCHB_KEYS/BATCHB_IDS
# are the 2-R65b additions; leaving them out keeps ubuntu-26.04's stored surface census valid.
BATCHB_KEYS = {"systemd.services", "/var/db/pkg", "qlist", "nix-channel", "nixos-version",
               "eselect news", "/run/current-system/sw/bin"}
BATCHB_ENUM = [e for e in ENUM if e["id"] in ("E-449", "E-450", "E-451", "E-452")]
ENUM = [e for e in ENUM if e["id"] not in ("E-449", "E-450", "E-451", "E-452")]
for c in CLASSES:
    keys0 = [k for k in c["keys"] if k not in BATCHB_KEYS]
    for fam in FAMILIES:
        if fam in FILTER_FAMS:
            continue
        g = FAM2GROUP[fam]
        hits = []
        for e in ENUM:
            cmd = e["cmd"].lower()
            if g == "macos" and "macos" not in e["families"]:
                continue
            if g != "macos" and "macos" in e["families"] and len(e["families"]) == 1:
                continue
            if any(k.lower() in cmd for k in keys0):
                hits.append(e["id"])
        c["enumerators_family"][fam] = sorted(set(hits))
ENUM = ENUM + BATCHB_ENUM

# classes with zero matched enumerators → flag
zero = [c["id"] for c in CLASSES if not any(c["enumerators_group"].values())]

FALLBACK = [
    ("systemctl list-dependencies", "init.services"), ("systemd-analyze cat-config", "init.config-layers"),
    ("systemctl list-jobs", "init.services"), ("rc-depend", "init.services"), ("openrc --version", "init.services"),
    ("plutil -p", "init.services"), ("plutil -lint", "init.services"), ("/sys/bus/pci", "devices.inventory"),
    ("df -hT", "storage.mounts"), ("mke2fs.conf", "storage.block"), ("kernel-img.conf", "boot.chain"),
    ("grub.d", "boot.chain"), ("sbctl", "boot.trust"), ("/System/Volumes", "boot.chain"),
    ("sshd_config.d", "identity.authn"), ("ls -Z", "policy.mac"), ("oscap", "policy.posture"),
    ("ipconfig getpacket", "network.interfaces"), ("/proc/*/exe", "runtime.processes"), ("systemd-cgls", "runtime.limits"),
    ("systemd-analyze calendar", "scheduling.jobs"), ("journalctl --list-boots", "logging.config"),
    ("/var/db/timezone", "locale.time-input"), ("cupsd", "registry.subsystems"), ("dnf repolist", "packages.sources"),
    ("nixos-option -l", "registry.declarative"), ("installer -pkg", "packages.installed"), ("brew list", "packages.installed"),
    ("apt-cache policy", "packages.sources"), ("obj.pkl", "cloud.provisioning"), ("gpg-pubkey", "crypto.trust"),
    ("trustd", "crypto.trust"), ("hw.perflevel0", "devices.inventory"),
]
for e in ENUM:
    if e["primary_class"]:
        continue
    for sub, cid in FALLBACK:
        if sub in e["cmd"]:
            e["primary_class"] = cid
            if cid not in e["classes"]:
                e["classes"].append(cid)
            break

def capstate(s):
    s0 = s.strip().lower()
    if s0.startswith("nothing") or s0.startswith("n/a"):
        return "none"
    return "partial"

for c in CLASSES:
    c["capture_state"] = capstate(c["captured"])

# ------------------------------------------------------------------ corpus cross-check
CORPUS_RE = {
 "init.services": r"^(systemd\.(service|socket|timer|target|mount|automount|swap|path|scope|slice|device|unit)|launchd\.plist|launchctl|init-d-script|openrc|rc-update(\.8)?|rc-status|rc-service|initctl|inittab|systemd-special|systemd\.special)$",
 "init.config-layers": r"^(systemd\.(unit|preset)|systemd\.negative|systemd\.positive|systemd-system\.conf|systemd-user\.conf|system\.conf\.d|user\.conf\.d|launchd\.plist)$",
 "kernel.knobs": r"^(proc_sys.*|sysctl\.conf|sysctl\.d)$",
 "kernel.modules": r"^(modprobe\.d|modprobe\.conf|modules-load\.d|modules\.dep|modules\.dep\.bin|proc_modules|lsmod)$",
 "kernel.interfaces": r"^(proc|proc_.*|sysfs|sys_.*)$",
 "devices.inventory": r"^(proc_cpuinfo|proc_devices|proc_partitions|proc_pci|proc_scsi|sysfs|sys_class.*|sys_bus|sys_devices|pci\.ids)$",
 "devices.udev": r"^(udev\.conf|udev\.conf\.d|udev|hwdb|devd\.conf)$",
 "devices.firmware": r"^(pstore\.conf|pstore\.conf\.d|sys_firmware|nvram)$",
 "storage.mounts": r"^(fstab|auto_master|autofs\.conf|mtab|swapon|filesystems|mke2fs\.conf|proc_mounts|proc_self)$",
 "storage.block": r"^(lvm\.conf|multipath\.conf|mdadm\.conf|crypttab|veritytab|integritytab|ext2|ext3|ext4|btrfs|xfs|e2fsck\.conf|fstab)$",
 "storage.attributes": r"^(crypttab|veritytab|integritytab|apfs|daylight|quota|mdadm\.conf)$",
 "boot.chain": r"^(grub|initramfs\.conf|dracut\.conf|mkinitcpio.*|loader\.conf|com\.apple\.Boot\.plist|systemd-boot|bootctl)$",
 "boot.trust": r"^(systemd\.pcrlock|systemd\.pcrlock\.d|veritytab|integritytab|com\.apple\.Boot\.plist|pcrlock)$",
 "identity.accounts": r"^(passwd|shadow|group|gshadow|master\.passwd|login\.defs|shells|adduser\.conf|deluser\.conf|subuid|subgid|nologin|gettytab|acct)$",
 "identity.authn": r"^(pam\.conf|pam\.d|pam_env\.conf|sudoers|sudoers\.ws|sudoers-rs|sudo\.conf|sshd_config|ssh_config|authorized_keys|krb5\.conf|hosts\.access|hosts\.allow|hosts\.deny|securetty|sepermit\.conf|faillock\.conf|pwhistory\.conf|login\.access)$",
 "identity.directory": r"^(nsswitch\.conf|ldap\.conf|krb5\.conf|nss|nscd\.conf|gai\.conf|host\.conf|ldif|slapd.*|nisplus_table|netgroup|ethers|networks|protocols)$",
 "identity.privilege": r"^(polkitd\.conf|sudoers|selinux|semanage\.conf|pam\.conf|capability\.conf|access\.conf|user_caps)$",
 "policy.mac": r"^(apparmor\.d|apparmor\.vim|semanage\.conf|selinux|tunables\.conf|sepermit\.conf|sandbox-exec)$",
 "policy.firewall": r"^(pf\.conf|pf\.os|libnftables-json|hosts\.allow|hosts\.deny|nftables\.conf)$",
 "policy.consent": r"^(spctl|csrutil|sandbox-exec|audit\.log|TCC|quarantine)$",
 "policy.audit-integrity": r"^(audit_control|audit_class|audit_user|audit_event|audit_warn|audit\.log|audit\.conf|auditd\.conf|libaudit\.conf|semanage\.conf)$",
 "network.interfaces": r"^(networks|netplan|systemd\.network|systemd\.link|systemd\.netdev|ethers|hostname|dhcpcd\.conf|ifupdown|interfaces)$",
 "network.addressing": r"^(resolv\.conf|resolved\.conf|resolved\.conf\.d|hosts|hosts\.access|hostname|gai\.conf|resolve\.conf|scutil|rtadvd\.conf|resolver)$",
 "network.listeners": r"^(services|protocols|inetd\.conf|xinetd\.conf|proc_net|proc_net_ipv4)$",
 "network.config-sources": r"^(netplan|systemd\.network|systemd\.link|systemd\.netdev|networkd\.conf|interfaces|dhcpcd\.conf|networks|NetworkManager\.conf|wpa_supplicant\.conf|dnsmasq\.conf|dhcpd\.conf)$",
 "runtime.processes": r"^(proc_stat|proc_loadavg|proc_uptime|proc_pid|proc_pid_status|proc_pid_stat|proc_vmstat|proc_meminfo|meminfo|ps)$",
 "runtime.limits": r"^(limits\.conf|cgroup|systemd\.resource-control|proc_pid_limits|proc_self|sys_fs_cgroup)$",
 "runtime.sessions": r"^(utmp|utmpx|wtmp|lastlog|logind\.conf|logind\.conf\.d|nologin|gettytab|ttytab|ttys)$",
 "scheduling.jobs": r"^(crontab|anacrontab|crond|at\.allow|at\.deny|cron\.allow|cron\.deny|periodic|cron)$",
 "logging.config": r"^(journald\.conf|journald\.conf\.d|journald@\.conf|rsyslog\.conf|syslog\.conf|syslogd\.conf|logrotate\.conf|newsyslog\.conf|asl\.conf|journal-remote\.conf)$",
 "diagnostics.capture": r"^(coredump\.conf|coredump\.conf\.d|sos\.conf|apport\.conf|spindump|sysdiagnose|reportcrash)$",
 "locale.time-input": r"^(localtime|timezone|locale|locale\.conf|locale\.gen|vconsole\.conf|keymaps|keyboard|charmap|tzfile|termcap|terminfo|term|adjtime_config|default-locale|console-setup|kbd)$",
 "env.defaults": r"^(environment|environment\.d|shells|profile|bash\.bashrc|zshrc|termcap|terminfo|nanorc|lesskey|dir_colors|skel)$",
 "registry.format": r"^(magic|mime\.types|mime\.convs|mailcap|elf|binfmt\.d|binfmt_misc|ld\.so\.conf|terminfo|termcap|services|protocols|pkg-config|update-alternatives)$",
 "registry.declarative": r"^(tmpfiles\.d|sysusers\.d|sysctl\.d|modules-load\.d|binfmt\.d|systemd\.preset|sysext\.conf|sysext\.conf\.d|confext\.conf|confext\.conf\.d|sysupdate\.d|sysupdate\.components|sysupdate\.features|environment\.d|repart\.d|preset)$",
 "registry.subsystems": r"^(postfix|postconf|aliases|mailcap|printers\.conf|cupsd\.conf|cups-files\.conf|lpadmin|lpstat|snmpd\.conf|snmp\.conf|nginx|httpd|apache|squid\.conf|rsyncd\.conf|cupsd-logs)$",
 "packages.installed": r"^(dpkg\.cfg|dpkg|apt\.conf|apt_auth\.conf|apt_preferences|nix\.conf|pkgutil|installer|receipts|pacman\.conf|apk|rpmrc)$",
 "packages.sources": r"^(sources\.list|apt\.conf|apt_preferences|nix\.conf|nix-profiles|repos\.conf|pacman\.conf|apk|zypp|dnf)$",
 "image.generations": r"^(nix-profiles|nix\.conf|loader\.conf|ostree|transactional|snapper|bless)$",
 "update.channel": r"^(softwareupdate|apt\.conf|dnf|zypp|pacman\.conf|apk|sources\.list|release-upgrades)$",
 "cloud.provisioning": r"^(cloud\.cfg|cloud-init|cloud-init\.cfg)$",
 "crypto.trust": r"^(ssl|openssl\.cnf|x509v3\.cnf|moduli|ssh_config|sshd_config|authorized_keys|krb5\.conf|ldap\.conf)$",
 "virt.containers": r"^(containers|nspawn|systemd\.nspawn|machinectl|docker)$",
 "virt.machines": r"^(hypervisor|sys_hypervisor|qemu|libvirt|virsh)$",
 "power.policy": r"^(pmset|powermetrics|systemd-sleep\.conf|logind\.conf|sleep\.conf\.d|tlp|tuned|thermald)$",
 "macos.defaults": r"^(defaults|plist|preferences|GlobalPreferences|com\.apple\..*)$",
 "macos.ioreg-profile": r"^(ioreg|system_profiler|IOKit|sysctl\.conf)$",
 "macos.mdm": r"^(profiles|ManagedClient|ConfigurationProfiles|mcx|SCPreferences)$",
 "macos.platform-tools": r"^(csrutil|spctl|fdesetup|socketfilterfw|sfltool|softwareupdate|tmutil|sysdiagnose|kmutil|bputil|bless|scutil|dscl|nvram|pmset|security|diskutil|launchctl|sysadminctl)$",
 "policy.posture": r"^(lynis|oscap|cis|hardening)$",
 "behavior.dynamic": r"^(dtrace|strace|opensnoop|fs_usage|eslogger|dtruss)$",
}

corpus = {}
sec_lists = {}
for fam in FAMILIES:
    p = os.path.join(DOCS, fam, "_manifest.jsonl")
    d = collections.defaultdict(list)
    for line in open(p):
        try:
            r = json.loads(line)
        except Exception:
            continue
        d[r.get("section")].append(r.get("name") or "")
    sec_lists[fam] = d

for c in CLASSES:
    rx = re.compile(CORPUS_RE.get(c["id"], r"$^"), re.I)
    cov = {}
    for fam in FAMILIES:
        d = sec_lists[fam]
        n5 = sum(1 for n in d.get("5", []) if rx.search(n))
        n8 = sum(1 for n in d.get("8", []) if rx.search(n))
        n7 = sum(1 for n in d.get("7", []) if rx.search(n))
        n1 = sum(1 for n in d.get("1", []) if rx.search(n))
        cov[fam] = {"sec5": n5, "sec8": n8, "sec7": n7, "sec1": n1}
    c["corpus"] = cov
    c["corpus_documented"] = [f for f in FAMILIES if (cov[f]["sec5"] + cov[f]["sec8"] + cov[f]["sec7"] + cov[f]["sec1"]) > 0]

# key pages presence matrix
KEY_PAGES = ["proc", "systemd.unit", "systemd.service", "systemd.timer", "systemd.network", "systemd.preset", "systemd.exec",
             "launchd.plist", "launchctl", "sysctl.conf", "pf.conf", "passwd", "master.passwd", "sudoers", "sshd_config", "pam.conf",
             "fstab", "auto_master", "crontab", "periodic", "tmpfiles.d", "sysusers.d", "sysctl.d", "polkitd.conf", "auditd.conf",
             "audit_control", "ldap.conf", "krb5.conf", "nsswitch.conf", "resolv.conf", "resolver", "hosts", "services", "magic",
             "mime.types", "terminfo", "termcap", "login.defs", "limits.conf", "cupsd.conf", "printers.conf", "newsyslog.conf",
             "rsyslog.conf", "journald.conf", "logrotate.conf", "syslog.conf", "asl.conf", "nix.conf", "nix-profiles",
             "configuration.nix", "modules.dep", "modprobe.d", "udev.conf", "sysfs", "proc_cpuinfo", "vconsole.conf", "locale.conf",
             "localtime", "shells", "environment", "environment.d", "os-release", "machine-id", "machine-info", "veritytab",
             "crypttab", "integritytab", "repart.d", "sysext.conf", "sources.list", "apt.conf", "dpkg.cfg", "apk-repositories",
             "pacman.conf", "repos.conf", "plist", "profiles", "csrutil", "spctl", "fdesetup", "tmutil", "softwareupdate",
             "socketfilterfw", "nvram", "scutil", "dscl", "pmset", "ioreg", "system_profiler", "audit_class", "audit_user",
             "systemd.resource-control", "systemd.pcrlock", "systemd.special", "hostname", "hosts.equiv", "ethers", "networks",
             "protocols", "sepermit.conf", "faillock.conf", "nologin", "utmp", "wtmp", "init-d-script", "inittab", "loader.conf",
             "dracut.conf", "initramfs.conf", "mkinitcpio.conf", "grub", "com.apple.Boot.plist", "apt_preferences", "pam.d",
             "authorized_keys", "ssh_config", "shadow", "group", "defaults"]
keymatrix = {}
for kp in KEY_PAGES:
    row = {}
    for fam in FAMILIES:
        d = sec_lists[fam]
        hit = None
        for sec in ("5", "8", "7", "1"):
            if kp in d.get(sec, []):
                hit = sec
                break
        row[fam] = hit
    keymatrix[kp] = row

# ------------------------------------------------------------------ outputs
COUNTER = collections.Counter
mode_hist_group = {}
for g in GROUPS:
    h = COUNTER()
    for c in CLASSES:
        h[MODE_NAME[c["mode"][g]]] += 1
    mode_hist_group[g] = dict(h)
mode_hist_family = {}
for fam in FAMILIES:
    h = COUNTER()
    for c in CLASSES:
        h[c["mode_by_family"][fam]] += 1
    mode_hist_family[fam] = dict(h)

grp_hist = {}
for g in GROUPS:
    h = COUNTER()
    for c in CLASSES:
        h[c["group"]] += 1
    grp_hist[g] = dict(h)

summary = {
    "classes_n": len(CLASSES),
    "enumerators_n": len(ENUM),
    "classes_by_group": dict(COUNTER(c["group"] for c in CLASSES)),
    "mode_by_group": mode_hist_group,
    "mode_by_family": mode_hist_family,
    "capture_state": dict(COUNTER(c["capture_state"] for c in CLASSES)),
    "enumerators_by_family": {f: sum(1 for e in ENUM if f in e["families"]) for f in FAMILIES},
    "enumerators_root": sum(1 for e in ENUM if e["root"]),
    "enumerators_conditional": sum(1 for e in ENUM if ("conditional" in e["notes"].lower() or "not installed" in e["notes"].lower() or "absent" in e["notes"].lower())),
    "classes_without_enumerator": zero,
    "corpus_documented_classes": sum(1 for c in CLASSES if c["corpus_documented"]),
}

catalogue = {
    "schema": "system-catalogue/1",
    "round": "2-R64",
    "protocol": "33",
    "generated": "2026-12-26",
    "family_groups": GROUPS,
    "families": FAMILIES,
    "summary": summary,
    "classes": [{k: v for k, v in c.items() if k != "keys"} for c in CLASSES],
}
enumerators = {
    "schema": "system-enumerators/1",
    "round": "2-R64",
    "protocol": "33",
    "generated": "2026-12-26",
    "n": len(ENUM),
    "by_family": summary["enumerators_by_family"],
    "by_primary_class": dict(COUNTER(e.get("primary_class") or "unassigned" for e in ENUM)),
    "root_required": summary["enumerators_root"],
    "enumerators": [{k: v for k, v in e.items() if not k.startswith("_")} for e in ENUM],
}
corr = {
    "schema": "system-correspondence/1",
    "round": "2-R64",
    "protocol": "33",
    "generated": "2026-12-26",
    "n": len(r64_corr.P),
    "by_status": dict(COUNTER(p["status"] for p in r64_corr.P)),
    "pairs": r64_corr.P,
    "notes": "draft: capability ids marked 'candidate' do not exist yet in CAP-classes.json; existing ids referenced: capability:service-control, capability:installed-package-query, capability:env-vars, capability:date-time, capability:disk-free-space, capability:current-user.",
}
corpusjson = {
    "schema": "system-corpus-crosscheck/1",
    "round": "2-R64",
    "generated": "2026-12-26",
    "per_class": {c["id"]: {"corpus": c["corpus"], "documented_in": c["corpus_documented"]} for c in CLASSES},
    "section_counts": {f: {s: len(sec_lists[f].get(s, [])) for s in ("5", "8", "7", "1")} for f in FAMILIES},
    "key_pages": keymatrix,
}

os.makedirs(OUT, exist_ok=True)
for name, obj in (("SYSTEM-catalogue.json", catalogue), ("SYSTEM-enumerators.json", enumerators),
                  ("SYSTEM-correspondence.json", corr), ("SYSTEM-corpus-crosscheck.json", corpusjson)):
    json.dump(obj, open(os.path.join(OUT, name), "w"), indent=1, ensure_ascii=False)
    print("wrote", name, os.path.getsize(os.path.join(OUT, name)))

json.dump({"summary": summary, "mode_hist_group": mode_hist_group, "mode_hist_family": mode_hist_family,
           "corpus": corpusjson}, open(os.path.join(SCRATCH, "r64_meta.json"), "w"))
print(json.dumps(summary, indent=1))
print("mode_by_group", json.dumps(mode_hist_group))
print("mode_by_family", json.dumps(mode_hist_family))
print("zero-enumerator classes", zero)
print("conditional enumerators", summary["enumerators_conditional"])
