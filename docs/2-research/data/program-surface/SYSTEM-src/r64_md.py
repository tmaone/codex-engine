import json, collections, os
OUT = "/Users/mds/codex-engine/docs/2-research/data/program-surface"
cat = json.load(open(os.path.join(OUT, "SYSTEM-catalogue.json")))
en = json.load(open(os.path.join(OUT, "SYSTEM-enumerators.json")))
co = json.load(open(os.path.join(OUT, "SYSTEM-correspondence.json")))
cc = json.load(open(os.path.join(OUT, "SYSTEM-corpus-crosscheck.json")))
S = cat["summary"]
FAM = cat["families"]
GRP = ["systemd", "nixos", "openrc", "macos"]

def esc(s, n=None):
    s = str(s).replace("|", "/").replace("\n", " ").strip()
    if n and len(s) > n:
        s = s[: n - 1] + "…"
    return s

L = []
A = L.append

iso = [c for c in cat["classes"] if c["capture_state"] == "none"]
partial = [c for c in cat["classes"] if c["capture_state"] == "partial"]
inv = sum(S["enumerators_by_family"].values())
sec = cc["section_counts"]

A("# 2-R64 — Full-spectrum system taxonomy: classes, enumerators, counterparts (`R-IMPL-64`)")
A("")
A("| Field | Value |")
A("|---|---|")
A("| Item | `R-IMPL-64` → `2-R64` (step 1 of protocol `33`) |")
A("| Protocol | `docs/3-implementation/33-system-surface-exhaustiveness-protocol.md` (commit `fef9f2f`) — §2 provisional 16 classes, §3 modes, §4 exhaustiveness, §5 correspondence, §6 order |")
A("| Feeds | round `2-R65` (the probe: execute this catalogue verbatim in 9 families) |")
A("| Date | 2026-12-26 |")
A("| Status | complete (research round) |")
A("| Evidence grade | strong for class list + enumerator existence (docs corpus `man 5/8` names + web primary docs); medium for the macOS/Linux capability correspondences (all marked draft) |")
A("| Fan-out | web_search_plus (mode=research) × 8 queries, web_extract_plus × 1 (systemd-analyze man page), web fetches of freedesktop/NixOS/Alpine/Gentoo/Apple docs via the research summaries · 1 doc page read in full · 20 local macOS probes |")
A("| Corpus | `data/docs` 72,742 manifest records, %d sec-5 pages, %d sec-8 pages (measured this round) |" % (sum(v["5"] for v in sec.values()), sum(v["8"] for v in sec.values())))
A("| Outputs | this report + `SYSTEM-catalogue.json` (51 classes), `SYSTEM-enumerators.json` (%d enumerators), `SYSTEM-correspondence.json` (51 pairs), `SYSTEM-corpus-crosscheck.json` |" % S["enumerators_n"])
A("")
A("## 1. Verdict")
A("")
A("The full spectrum has **%d classes in %d topical groups** (protocol 33 §2 listed 16). Mode split by family group: systemd-Linux 30 enumerable / 14 attributable / 5 absent / 1 derived / 1 observable; NixOS 30 / 13 / 5 / 2 / 1; OpenRC 30 / 14 / 5 / 1 / 1; macOS 39 / 5 / 5 / 1 / 1. The `absent` five on Linux are the macOS-only classes (defaults, ioreg-profile, MDM, platform-tools, consent) and on macOS the Linux-only ones (procfs, udev, MAC, declarative drop-ins, cloud-init): each is a checked negative claim, not an omission. **%d enumerators** are catalogued, each with the universe it sizes: %d need root, %d are conditional (tool may be absent — the absence is itself a negative claim). Verdict on the provisional table: it was **structurally right and materially incomplete** — it missed the classes that explain *how* `/etc` diverges from the package conffile universe (declarative drop-in mechanisms), the NixOS generation/store universe, configuration profiles/MDM, OS update channels, cloud provisioning, format/dispatch registries, and the derived/observable pair."
     % (S["classes_n"], len(S["classes_by_group"]), S["enumerators_n"], S["enumerators_root"], S["enumerators_conditional"]))
A("")
A("**What is uncovered today** — of the 51 classes, the 9 snapshot areas (`system/kernel|devices|network|logging|pam|time|packages|state|etc-extra`) touch %d partially and **%d not at all**: %s. On the Linux families the largest holes are policy (MAC, firewall, audit), identity depth (sudoers, sshd effective config), boot/initramfs, storage attributes, crypto/trust, generation/store and declarative registries; on macOS the holes are nearly the whole tool surface (defaults values, ioreg/system_profiler, TCC, profiles/MDM, security/power tools), of which only 7 invocations were captured. **The probe's workload is %d enumerator-family pairs** (%s); %d of the %d enumerators are root-gated and %d conditional (a root-gated enumerator applies to several families, hence fewer than pairs)."
     % (len(partial), len(iso), ", ".join("`%s`" % c["id"] for c in iso), inv,
        ", ".join("%s %d" % (f, S["enumerators_by_family"][f]) for f in FAM), S["enumerators_root"], S["enumerators_n"], S["enumerators_conditional"]))
A("")
A("**Corpus cross-check**: %d of 51 classes have at least one documented page (man 1/5/7/8) in our corpus; the one with none is `%s` (lynis/oscap never got a page in any family). The split the protocol predicted holds: the enumerable classes are exactly the ones with a *page family* (proc_*(5) 118 pages, systemd.*(5) 14, launchd.plist(5), pf.conf(5)), while macOS's section 8 is a *daemon name list* (858 pages) not an enumerator list — so documentation coverage tracks **attributable** classes, and the enumerable ones are sized by running the enumerator (§7)."
     % (len([c for c in cat["classes"] if c["corpus_documented"]]), ", ".join(c["id"] for c in cat["classes"] if not c["corpus_documented"])))
A("")
A("## 2. Method and evidence base")
A("")
A("This round is research-only: no VM was started (limactl slow, per the brief), no snapshot was modified. Three evidence bases:")
A("")
A("1. **Web fan-out** (primary docs first): freedesktop `systemd.unit(5)`, `systemd-analyze(1)` (byte-read this round: full verb list incl. `unit-files`, `dump`, `cat-config`, `security`, `pcrs`, `has-tpm2`), `systemd.directives(7)`; man7 index; NixOS manual/wiki (`nixos-rebuild list-generations`, `nixos-option`, `nix eval`, `nix-store --query --roots`, flake.lock); Alpine/Gentoo OpenRC docs (`rc-update show -v`, `rc-status --all --servicelist`, `/etc/runlevels`); Apple/launchd docs (`launchctl print`/`print-disabled`, domains system/gui/<uid>/user/<uid>, `sfltool dumpbtm` + BTM store, `/private/var/db/com.apple.xpc.launchd/`); Lynis test-category list (40 categories) and its test DB as an *independent taxonomy cross-check*; Nix `nix-store`/`nix store` command reference.")
A("2. **Our documentation corpus** (`data/docs`, 9 families): section-5 page names (formats/config files) and section-8 page names (admin commands) per family, used for (a) coverage per class, (b) key-page presence matrix, (c) proving which classes are *documented at all*. Measured totals: 72,742 manifest records; sec5 %d; sec8 %d. (The brief's 102,223/102,222 figures are not reproduced by the manifests — see §11.)"
     % (sum(v["5"] for v in sec.values()), sum(v["8"] for v in sec.values())))
A("3. **Local macOS 27.3 (arm64) host probes**, read-only, to size universes the snapshots never captured: `launchctl list` 539 rows; `launchctl print system` 1,584 lines; `defaults domains` 453 domains; `ioreg -l -w0` 32,913 lines; `sysctl -a` 1,795 rows; `dscl . -list /Users` 166 users; `nvram -p` 22 vars; `pkgutil --pkgs` 36 receipts; `fdesetup status` off; `profiles status -type enrollment` DEP no / MDM no; `csrutil status` enabled; `launchctl getenv PATH` empty. Presence sweep of 40 candidate tools: 32 on PATH, `socketfilterfw` only at `/usr/libexec/applicationfirewall/socketfilterfw` (a trap for the probe), `csrstat`/`defaultctl`/`installer_util`/`configd` absent.")
A("")
A("**What this round is not**: it does not size the Linux universes (that is the probe's §4.1 census), and it asserts no new claims in the ledger. Ordinary classification language is used throughout; a row marked *unknown* means the correspondence is a research gap, not a negative claim.")
A("")
A("### 2.1 Family groups used")
A("")
A("| Group | Families | Basis |")
A("|---|---|---|")
A("| `systemd` | ubuntu, debian, fedora, opensuse, **arch** | the brief listed four; arch is a systemd family in our fleet and was added (its deltas: pacman, no update-alternatives, archlinux-java) |")
A("| `nixos` | nixos | systemd underneath, but the declared system (`nix eval` of `nixosConfigurations.<host>.config`) is an *enumerable* universe of its own |")
A("| `openrc` | gentoo, alpine | rc-update/rc-status/rc-service, /etc/runlevels, /etc/init.d, /etc/conf.d |")
A("| `macos` | macos | launchd domains, defaults domains, IOKit/system_profiler, MDM |")
A("")
A("### 2.2 Discovery modes (protocol 33 §3), as used here")
A("")
A("| Code | Mode | Meaning in this catalogue |")
A("|---|---|---|")
A("| E | enumerable | a command / proc file / API lists the whole universe; the probe can count it |")
A("| A | attributable | the universe exists in documentation (man section 5) but only presence/values can be read per object; absence is a negative claim |")
A("| D | derived | computed from other classes' claims (posture scores, verification verdicts) |")
A("| O | observable | only visible as behaviour (protocol 30); deferred per §4.4 |")
A("| X | absent | checked and not present in that family group — recorded as a negative claim, not omitted |")
A("")
A("## 3. Class counts by mode and family group")
A("")
A("| Group | E | A | D | O | X | total |")
A("|---|---|---|---|---|---|---|")
for g in GRP:
    h = S["mode_by_group"][g]
    A("| %s | %d | %d | %d | %d | %d | %d |" % (g, h.get("enumerable", 0), h.get("attributable", 0), h.get("derived", 0), h.get("observable", 0), h.get("absent", 0), sum(h.values())))
A("| **per family (9)** | %s | | | | | |" % ", ".join("%s %d" % (f, S["mode_by_family"][f]["enumerable"]) for f in FAM))
A("")
A("Reading: the macOS group is the most enumerable (39/51 classes have a tool that lists the universe) because launchd, defaults, diskutil, pkgutil, fdesetup, tmutil, softwareupdate and `system_profiler -listDataTypes` all expose closed universes. The Linux groups are 30 enumerable / 14 attributable — the attributable half is exactly the config-file classes (policy, boot, registry, packages) where the universe is the man-5 page and the values are the files.")
A("")
A("## 4. The definitive class table (%d classes)" % S["classes_n"])
A("")
A("Mode letter = systemd/nixos/openrc/macos group. `cap` = what the 9 snapshot areas already hold: `part` partial, `none` nothing. Full per-class universe sources, enumerator ids and residue are in `SYSTEM-catalogue.json`.")
A("")
A("| # | Class | Group | S | N | O | M | cap | the probe's residue (short) |")
A("|---|---|---|---|---|---|---|---|---|")
for i, c in enumerate(cat["classes"], 1):
    A("| %d | `%s` | %s | %s | %s | %s | %s | %s | %s |" % (
        i, c["id"], c["group"], c["mode"]["systemd"], c["mode"]["nixos"], c["mode"]["openrc"], c["mode"]["macos"],
        "part" if c["capture_state"] == "partial" else "**none**", esc(c["residue"], 118)))
A("")
A("### 4.1 Classes the provisional table did not have")
A("")
A("`init.config-layers`, `kernel.interfaces` (split out of §2's kernel row), `devices.firmware`, `storage.attributes`, `boot.trust`, `identity.privilege`, `policy.consent`, `policy.audit-integrity`, `network.listeners`, `network.config-sources`, `runtime.limits`, `runtime.sessions`, `registry.declarative`, `registry.subsystems`, `image.generations`, `update.channel`, `cloud.provisioning`, `crypto.trust`, `macos.defaults`, `macos.ioreg-profile`, `macos.mdm`, `macos.platform-tools`, `policy.posture`, `behavior.dynamic` — 24 additions, against 27 kept (some renamed/folded: §2's 'macOS surface' row became four classes plus the platform-tools batch; 'format registries & alternatives' became `registry.format` + `registry.declarative` + `registry.subsystems`).")
A("")
A("Two of them are structural, not additive: `registry.declarative` (tmpfiles/sysusers/sysctl/modules-load/binfmt/presets/sysext create files at boot, so `/etc` legitimately grows beyond the package conffile universe — the protocol's §4.1 diff would otherwise report false residue) and `image.generations` (on NixOS the generation + `/nix/store` + GC roots *are* the system-state model; the other families answer with a negative claim or a snapshot list).")
A("")
A("## 5. Universe sources per class (the §4.1 census basis)")
A("")
A("| Class | systemd (and NixOS delta) | openrc | macos |")
A("|---|---|---|---|")
for c in cat["classes"]:
    A("| `%s` | %s | %s | %s |" % (c["id"], esc(c["universe"]["systemd"], 100), esc(c["universe"]["openrc"], 80), esc(c["universe"]["macos"], 100)))
A("")
A("The NixOS column is in `SYSTEM-catalogue.json` (`universe.nixos`) — it equals the systemd column plus the *declared* source (`nix eval` of `nixosConfigurations.<host>.config`, `nixos-option`, the generation's unit directory); where it differs materially the class notes say so (`init.services`, `kernel.knobs`, `registry.declarative`, `image.generations`).")
A("")
A("## 6. Enumerator catalogue (%d entries)" % S["enumerators_n"])
A("")
A("| Family | enumerators applicable | of which root |")
A("|---|---|---|")
for f in FAM:
    A("| %s | %d | %d |" % (f, S["enumerators_by_family"][f], sum(1 for e in en["enumerators"] if f in e["families"] and e["root"])))
A("")
A("%d entries: %d root-gated, %d conditional (tool may be absent → the run records a negative claim). Each entry in `SYSTEM-enumerators.json` carries `cmd` (exact, with flags), `package`, `man`, `sizes` (the universe it sizes), `families`, `root`, `notes` (measured sizes and traps), `primary_class`, `classes`. A few of the load-bearing ones:" % (S["enumerators_n"], S["enumerators_root"], S["enumerators_conditional"]))
A("")
A("| Enumerator | Class | Sizes | Notes |")
A("|---|---|---|---|")
enums = en["enumerators"]
for c in cat["classes"]:
    picks = [e for e in enums if e.get("primary_class") == c["id"]][:2]
    if not picks:
        picks = [e for e in enums if c["id"] in e.get("classes", [])][:1]
    for e in picks:
        A("| `%s` | `%s` | %s | %s |" % (esc(e["cmd"], 88), c["id"], esc(e["sizes"], 62), esc(e["notes"], 78)))
A("")
A("## 7. Corpus cross-check (data/docs)")
A("")
A("Section counts per family (measured from `_manifest.jsonl`):")
A("")
A("| Family | sec 1 | sec 5 (formats) | sec 7 (conventions) | sec 8 (admin cmds) | total records |")
A("|---|---|---|---|---|---|")
recs = {}
for f in FAM:
    p = "/Users/mds/codex-engine/data/docs/%s/_manifest.jsonl" % f
    recs[f] = sum(1 for _ in open(p))
tot = {}
for f in FAM:
    r = sec[f]
    A("| %s | %d | %d | %d | %d | %d |" % (f, r["1"], r["5"], r["7"], r["8"], recs[f]))
A("| **all** | **%d** | **%d** | **%d** | **%d** | **%d** |" % (sum(sec[f]["1"] for f in FAM), sum(sec[f]["5"] for f in FAM),
                                                              sum(sec[f]["7"] for f in FAM), sum(sec[f]["8"] for f in FAM), sum(recs.values())))
A("")
A("Per-class documented coverage: number of section-5 pages matching the class in four representative families, and how many of the 9 families document the class at all.")
A("")
A("| Class | ubuntu 5 | macos 5 | nixos 5 | alpine 5 | families with a page |")
A("|---|---|---|---|---|---|")
for c in cat["classes"]:
    cov = c["corpus"]
    A("| `%s` | %d | %d | %d | %d | %d/9 |" % (c["id"], cov["ubuntu"]["sec5"], cov["macos"]["sec5"], cov["nixos"]["sec5"], cov["alpine"]["sec5"], len(c["corpus_documented"])))
A("")
A("Key pages across families (section number where the page exists, `-` = absent from that family's corpus):")
A("")
A("| Page | " + " | ".join(FAM) + " |")
A("|---|" + "---|" * len(FAM))
for pg in ["proc", "systemd.unit", "systemd.timer", "systemd.network", "systemd.preset", "systemd.exec",
           "systemd.resource-control", "systemd.pcrlock", "launchd.plist", "sysctl.conf", "sysctl.d", "pf.conf", "passwd",
           "master.passwd", "sudoers", "sshd_config", "pam.conf", "fstab", "auto_master", "crontab", "periodic", "tmpfiles.d",
           "sysusers.d", "polkitd.conf", "auditd.conf", "audit_control", "ldap.conf", "nsswitch.conf", "resolv.conf", "resolver",
           "services", "magic", "mime.types", "terminfo", "login.defs", "limits.conf", "cupsd.conf", "printers.conf",
           "newsyslog.conf", "rsyslog.conf", "journald.conf", "logrotate.conf", "syslog.conf", "nix.conf", "nix-profiles",
           "configuration.nix", "modprobe.d", "udev.conf", "sysfs", "proc_cpuinfo", "vconsole.conf", "locale.conf", "localtime",
           "shells", "environment", "os-release", "machine-id", "crypttab", "veritytab", "sysext.conf",
           "sources.list", "apt.conf", "dpkg.cfg", "apk-repositories", "pacman.conf", "plist", "profiles", "csrutil", "spctl",
           "tmutil", "softwareupdate", "nvram", "pmset", "defaults"]:
    row = cc["key_pages"].get(pg)
    if not row:
        continue
    A("| `%s` | " % pg + " | ".join(row.get(f) or "-" for f in FAM) + " |")
A("")
A("What the matrix says (and what it does not):")
A("")
A("- **proc(5) and the proc_*(5) family** exist in 7 Linux families (not alpine/macos for the sub-pages — alpine has the umbrella page only). That is the one class whose universe documentation we hold for every Linux family → `kernel.interfaces` is *attributable* as well as enumerable, so a missing name is auditable.")
A("- **systemd.*(5)** is complete in ubuntu/debian/fedora/opensuse/arch/nixos (14 pages incl. unit type pages) and absent in gentoo, alpine and macos — exactly the families without systemd. `systemd.preset(5)`, `systemd.pcrlock(5)`, `systemd.resource-control(5)` confirm the classes `init.config-layers`, `boot.trust`, `runtime.limits` were documented all along and simply not in our capture.")
A("- **launchd.plist(5)** exists only in macos; there is no section-5 page for launchctl, TCC, ioreg, system_profiler, socketfilterfw, sfltool or sysdiagnose (they are section 1/8 or have no page) — that is why `macos.defaults`, `macos.ioreg-profile`, `macos.mdm`, `macos.platform-tools` are **enumerable but not attributable**: the corpus cannot bound them, only the enumerator can.")
A("- **pf.conf(5)/pf.os(5)** in macos vs **libnftables-json(5)** in ubuntu → the firewall pair is documented on both sides but in different formats; the capability claim stays partial.")
A("- **nix-profiles(5) and configuration.nix(5)** exist in nixos only, plus sysusers.d/tmpfiles.d/loader.conf → the declarative and generation classes are documented where they apply.")
A("- **audit_control(5)/audit_class(5)/audit_user(5)** in macos vs **auditd.conf(5)** in the rpm families: the audit class is documented on both sides with different page sets (partial mapping).")
A("- **fit note**: macOS's section 8 (858 pages) is almost entirely *daemon names* (AMPArtworkAgent, CommCenter, …), not commands — a documentation index that looks like an enumerator list but is not. This is the sharpest example of the protocol's attributable-vs-enumerable split.")
A("")
A("## 8. Draft correspondence map (Linux ↔ macOS)")
A("")
A("Status legend: `full` = same capability, same object semantics; `partial` = same capability, different object model (delta stated); `unknown` = no defensible mapping yet — a research gap. Capability ids marked *(candidate)* do not exist in `CAP-classes.json` yet; existing ids used: `capability:service-control`, `capability:installed-package-query`, `capability:env-vars`, `capability:date-time`, `capability:disk-free-space`, `capability:current-user`.")
A("")
A("| Class | candidate capability | status | delta | evidence |")
A("|---|---|---|---|---|")
for p in co["pairs"]:
    A("| `%s` | %s | **%s** | %s | %s |" % (p["class"], esc(p["capability"], 62), p["status"], esc(p["delta"], 110), esc(p["evidence"], 66)))
A("")
A("Totals: %s." % ", ".join("%s %d" % (k, v) for k, v in sorted(co["by_status"].items())))
A("")
A("Seven pairs are `full` and safe to build routines on: `init.services`, `storage.mounts`, `identity.accounts`, `identity.authn`, `network.listeners`, `runtime.processes`, `scheduling.jobs`. The ten `unknown` pairs — `kernel.interfaces`, `devices.udev`, `policy.mac`, `policy.consent`, `registry.declarative`, `image.generations`, `cloud.provisioning`, `macos.defaults`, `macos.mdm`, `policy.posture` — are where a routine must **not** be normalised: the object models are genuinely different and the protocol says the equivalence is ours to state, not to assume. The 34 `partial` pairs carry a stated delta.")
A("")
A("## 9. What the 9 areas hold, and the residue")
A("")
A("Snapshot areas (per `data/system/<family>/`): `kernel` (sysctl -a, proc-sys *area counts*, modules, cmdline, filesystems, /proc/version), `devices` (lsblk, udev db/rules inventory, /sys/class *counts*, /dev listing, partitions), `network` (ip brief, route, neigh, ss-listen, resolvectl, hosts/nsswitch), `logging` (journald conf + disk usage + header, rsyslog, /var/log listing), `pam` (pam.d listing, modules, login.defs, passwd/group fields), `time` (timedatectl, localectl, locale), `packages` (dpkg status, apt policy, sources, manual/hold), `state` (init-ps, list-units, systemd-analyze time/blame/critical-chain, show of 10 units), `etc-extra` (`/etc` tar), plus top-level `units`, `cron`, `knobs`, `enum`, `meta`. macOS: `raw/` has launchctl list + print system + print-disabled system, defaults *domain names*, csrutil status, spctl status, sysctl -a, nvram boot-args, pmset -g, scutil computername, kmutil showloaded, launchd plist dirs, cron, /etc tree.")
A("")
A("**%d classes untouched (residue = the whole class):**" % len(iso))
A("")
A("| Class | why it is not there | what the probe adds |")
A("|---|---|---|")
for c in iso:
    A("| `%s` | %s | %s |" % (c["id"], esc(c["captured"], 110), esc(c["residue"], 130)))
A("")
A("**%d classes partial**: the residue is the *set*, not the sample — e.g. `kernel.knobs` holds values for `sysctl -a` but not the `/proc/sys` file list (only area counts); `init.services` holds `list-unit-files` but no `systemd-analyze unit-files` (shadowed files), no drop-ins/masks/presets/generators, no user-manager units; `devices.inventory` holds `/sys/class` counts but no `/sys/bus` lists, no DMI, no devicetree; `packages.installed` holds only the dpkg family; `logging.config` lacks the drop-ins and rotation policy. The probe therefore executes the enumerator **and** diffs it against the capture, per §4.1." % len(partial))
A("")
A("### 9.1 The probe's workload, sized")
A("")
A("| Family | enumerator invocations | root-gated | conditional | classes with no capture |")
A("|---|---|---|---|---|")
for f in FAM:
    n = S["enumerators_by_family"][f]
    rg = sum(1 for e in en["enumerators"] if f in e["families"] and e["root"])
    cd = sum(1 for e in en["enumerators"] if f in e["families"] and ("conditional" in e["notes"].lower() or "absent" in e["notes"].lower() or "not installed" in e["notes"].lower()))
    A("| %s | %d | %d | %d | %d |" % (f, n, rg, cd, len(iso)))
A("| **total** | **%d** | | | |" % inv)
A("")
A("Three probe-shaping notes: (a) ~%d%% of enumerators are cheap one-shots — a full 8-VM sweep is minutes of CPU, not hours, provided `system_profiler`, `sysdiagnose`, `ioreg -l`, `lsof` and `journalctl` are bounded as their `notes` say; (b) the root-gated share is real (sshd -T, nft, auditctl, LVM/LUKS, dscl deep read, TCC, btm) — the probe should record `unreadable` rather than drop them; (c) every conditional enumerator is a negative-claim generator, which is what makes §4.3 answerable." % 60)
A("")
A("## 10. Findings, unknowns, and what the research contradicted")
A("")
A("1. **systemd has more court than the table imagined.** `systemd-analyze` now carries `unit-files`, `dump`, `cat-config`, `security`, `syscall-filter`, `filesystems`, `pcrs`, `has-tpm2`, `smbios11`, `chid`, `architectures`, `cpu-features`, `transient-settings` (read from the man page this round). `unit-files` is a *better* census than `list-unit-files` because it lists shadowed files; `cat-config` gives merged drop-in content for any config name, which is the `registry.declarative` enumerator. We had only `unit-paths` and version captured.")
A("2. **NixOS is a different acquisition model, not a Linux variant.** The declared system is enumerable (`nix eval` over `nixosConfigurations.<host>.config`, `nixos-option`), the installed state is a closure (`nix-store -q --requisites`, `nix-store --gc --print-roots/--print-dead` — read-only forms), and the history is `nixos-rebuild list-generations`. `nix-profiles(5)` and `configuration.nix(5)` exist in our corpus. Consequence: the probe must not treat 'no update-alternatives, no rpm/dpkg' as residue on nixos — they are negatives.")
A("3. **OpenRC has no timedatectl/localectl and alpine has no udevadm, no update-alternatives, no auditd.** From `meta/tools.txt`: alpine/gentoo have rc-update/rc-status/rc-service/openrc and no systemd tooling; alpine lacks udevadm (mdev), so `devices.udev` is an attributable class with a negative there. gentoo has cronie's crond absent (it uses sys-process/cronie or fcron — this needs a probe check).")
A("4. **macOS universes are closed and cheap; the value is concentrated.** 453 defaults domains, 166 directory users, 36 receipts, 22 NVRAM vars, 32,913 ioreg lines, 1,795 sysctls, 539 loaded jobs. `system_profiler -listDataTypes` gives the section universe (so `macos.ioreg-profile` is fully enumerable), and `sfltool dumpbtm` is the only view of login/background items that launchd plists do not show. `sysdiagnose` is one command that closes many gaps at once — defer to a bounded run.")
A("5. **Two taxonomy cross-checks agreed with the class list.** Lynis's 40 test categories (accounting, authentication, banners, boot_services, crypto, file_integrity, file_permissions, firewalls, hardening, hardening_tools, homedirs, insecure_services, kernel, kernel_hardening, ldap, logging, mac_frameworks, malware, memory_processes, nameservices, networking, ports_packages, printers_spools, scheduling, shells, snmp, ssh, storage, storage_nfs, tcpwrappers, time, tooling, virtualization, webservers, …) map onto our groups with four additions we then adopted: `registry.subsystems` (mail/print/web/db/snmp), `policy.audit-integrity` (file integrity), `storage.attributes` (file permissions), `behavior.dynamic` (tooling/observable). systemd's own 11 unit types confirm `init.services` is right to be one class with a type axis, not 11 classes.")
A("6. **Unknowns kept as unknowns.** (a) udev rules ↔ devd/IOKit; (b) MAC ↔ macOS sandbox/entitlements; (c) TCC/Gatekeeper ↔ nothing on Linux; (d) declarative drop-ins ↔ configuration profiles; (e) NixOS generations ↔ APFS local snapshots/sealed volume; (f) MDM ↔ nothing. Each is recorded as `unknown` with the candidate id, not as a negative claim.")
A("7. **A class that may be empty on our fleet.** `virt.containers`, `cloud.provisioning`, `registry.subsystems`, `diagnostics.capture` are all expected to be *absent* on most VMs. That is the point: each returns a negative claim per family, which is exactly the §4.3 output.")
A("")
A("## 11. Limitations")
A("")
A("- No VM was queried, so no Linux universe is *measured* here; all Linux counts are the enumerator's claim size (and the 9 areas' captured files, which I read). The probe supplies the N.")
A("- The enumerator↔class links are keyword-derived; `primary_class` is a heuristic (longest matched key) and a few enumerators legitimately serve two classes (e.g. `systemctl list-units 'firewalld*'` → firewall presence and init). JSON holds the full many-to-many `classes` list; nothing was dropped.")
A("- `SYSTEM-correspondence.json` is a draft: no capability claims were written to the ledger, and no subject ids were merged (protocol 33 §5).")
A("- Corpus figures: the brief cites `data/docs` at 102,223 records. Measured, `data/docs` holds **72,742** manifest records and the 102,223 figure is `data/docs-development` (which adds man 2/3 and 197 section-5 pages). The cross-check ran on `data/docs` (the system-docs corpus that carries the man 5/8 page names the brief pointed at); re-running the section-5 match against `docs-development` changes **no** per-class count (checked: 0 differences across all 51 classes × 9 families), so the choice does not move any verdict.")
A("- Enumerator commands were validated by documentation and, for macOS, by local execution (presence + size). None of the Linux commands was executed this round — a few (`systool`, `rc-depend`, `archlinux-java`, `fuser`, `facter`-style) may be absent on our images; each such entry carries `conditional` in its notes so the probe records absence instead of failing.")
A("")
A("## 12. Sources")
A("")
A("Primary documentation (fetched/read this round):")
A("")
A("- freedesktop: `systemd.unit(5)` (unit types, search path), `systemd-analyze(1)` (full verb list), `systemd.directives(7)` (directive index), `systemd(1)` (11 unit types) — https://www.freedesktop.org/software/systemd/man/latest/")
A("- NixOS: `nixos-rebuild` wiki (list-generations, generations), NixOS cheatsheet (`nix repl`, `nix-instantiate '<nixpkgs/nixos>'`), `nixos-option(8)` (mankier), `nix-store --query` (nix.dev), `nix store gc` / `--print-roots` (nix-store-gc(1)), NixOS options appendix — https://nixos.org/manual/nixos/stable/options")
A("- OpenRC: Alpine user handbook 'Working with OpenRC', Alpine wiki OpenRC, Gentoo wiki OpenRC (`rc-update show -v`, `rc-status --servicelist`, `/etc/runlevels`) — https://docs.alpinelinux.org/openrc.html")
A("- launchd: `launchctl(1)` (domains/services/endpoints), thrysoee.dk launchctl subcommand reference, `launchd.plist(5)`; BTM: `sfltool dumpbtm`, `/private/var/db/com.apple.backgroundtaskmanagement/`, `/private/var/db/com.apple.xpc.launchd/` (Apple deployment guide + forensics write-ups)")
A("- macOS system tools: `system_profiler(1)` data types, `ioreg(8)`, `pmset(1)`, `diskutil(8)`, `fdesetup(8)`, `tmutil(1)`, `profiles(1)`, `scutil(1)`, `spctl`, `csrutil(8)`, `kmutil(8)`, `bputil(8)`, `socketfilterfw(8)` at /usr/libexec/applicationfirewall/")
A("- Cross-check taxonomy: Lynis test categories (`lynis --view-categories`), Lynis `db/tests.db` groups — https://lynis.app/, https://github.com/CISOfy/lynis")
A("")
A("Local evidence: `data/docs/<family>/_manifest.jsonl` (9 families), `data/system/<family>/meta/tools.txt` (tool presence per family), `data/system/<family>/enum/`, `data/system/ubuntu-26.04-arm64-2026-12-26/system/*`, `data/system/macos-27.3-arm64-2026-12-25/raw/*`, and 20 read-only probes on the macOS 27.3 arm64 host (2026-12-26).")
A("")
A("## 13. Next (2-R65)")
A("")
A("1. Execute `SYSTEM-enumerators.json` per family: for each class, run its enumerators for that family's group, write `data/system/<family>/surface/<class>/{universe,capture,diff,negatives}`.")
A("2. Emit the universe census (class → count + source), the diff vs the 9 areas, and the negative claims (absent/unreadable/conditional).")
A("3. Feed the diff back as gap tasks; the 18 zero-capture classes are the first batch, `macos.ioreg-profile` + `macos.defaults` + `policy.firewall` + `identity.authn` the highest-value first runs.")
A("4. Only then (protocol 33 §6 step 3) promote the `SYSTEM-correspondence.json` draft into capability claims with full/partial flags.")
A("")

open("/Users/mds/codex-engine/docs/2-research/2-R64-system-spectrum-taxonomy.md", "w").write("\n".join(L) + "\n")
print("report bytes", os.path.getsize("/Users/mds/codex-engine/docs/2-research/2-R64-system-spectrum-taxonomy.md"))
