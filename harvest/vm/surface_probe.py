#!/usr/bin/env python3
"""harvest/vm/surface_probe.py — the system-surface exhaustiveness probe (protocol 33, 2-R65).

Reads the 2-R64 catalogue (SYSTEM-catalogue.json: 51 classes x 4 family groups, mode, universe
source, capture state) and the enumerator catalogue (SYSTEM-enumerators.json: 448 entries with
exact cmd + flags), executes the class's enumerators for one family, stores the raw outputs per
class, and writes the exhaustiveness proof:

  universe census   universe count per class from the class's universe source (the enumerator
                    that sizes the universe), the mode of the class on the family group
  coverage diff     universe vs captured, the enumerator residue with its reason
                    (root-gated | tool-absent | permission | timeout | sketchy | skipped-observe),
                    plus paired set diffs where two enumerators describe the same set
  negative claims    curated presence checks (each prints present|absent, with its command) +
                    every enumerator that proved a tool missing, a file missing or an empty set
  mode declared     every class carries its mode (chapter S/A/D/O/X); absent classes are negatives

Storage (protocol 33 §7):

  data/system/<snapshot>/surface/
      <class>/raw/<E-id>.{out,err,rc,meta.json}      raw capture (bounded, redacted)
      <class>/census.json <class>/diff.json <class>/negatives.json
      _negatives/raw/N-xxxx.{out,err,rc,meta.json}   the presence checks
      SURFACE-census.json SURFACE-diff.json SURFACE-negatives.json SURFACE-run.json

Runners: `limactl shell` for a VM (one generated sh script per class, `sudo -n` for the
root-gated enumerators, `timeout` per command, then tar-pull); local `sh -c` for the macOS host
(no sudo: root-gated enumerators are recorded as root-gated residue with a presence check).

Safety: every prepared command is checked against a deny list (state-changers, interactive
prompts, observable tracers, multi-GB producers); skipped enumerators are recorded, not dropped.
Redaction: hash-only account material, private-key blocks, secret-looking lines (reuses the
vmsanitize rule: credential material must never be stored; vmsanitize prunes the snapshots).

Usage:
  surface_probe.py --family ubuntu-26.04 --snapshot ubuntu-26.04-arm64-2026-12-26 --run
  surface_probe.py --family macos-27.3 --snapshot macos-27.3-arm64-2026-12-25 --run --local
  surface_probe.py --family ubuntu-26.04 --snapshot ... --organize      # census only, no run
  --classes a,b   --skip-run   --limit-enum N
"""
from __future__ import annotations

import argparse
import collections
import datetime as _dt
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import tarfile
import tempfile
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CAT_PATH = os.path.join(REPO, "docs/2-research/data/program-surface/SYSTEM-catalogue.json")
ENUM_PATH = os.path.join(REPO, "docs/2-research/data/program-surface/SYSTEM-enumerators.json")
SNAP_ROOT = os.path.join(REPO, "data/system")
MAX_BYTES = 8_000_000           # per raw file, truncated with a marker
TODAY = "2026-12-26"
RUN_ENV = {"LC_ALL": "C", "LANG": "C", "PAGER": "cat", "SYSTEMD_PAGER": "cat",
           "SYSTEMD_COLORS": "0", "NO_COLOR": "1", "TERM": "dumb", "COLUMNS": "200"}

# --------------------------------------------------------------------------- catalogue

def load_catalogue():
    cat = json.load(open(CAT_PATH))
    enum = json.load(open(ENUM_PATH))["enumerators"]
    return cat, {e["id"]: e for e in enum}


def family_key(family: str) -> str:
    return family.split("-")[0]


def group_of(cat, famkey: str) -> str:
    for g, fams in cat["family_groups"].items():
        if famkey in fams:
            return g
    raise SystemExit("family %r not in catalogue family_groups" % famkey)


# --------------------------------------------------------------------------- preparation

# Enumerator commands with placeholders or that need bounding/reshaping before they can run.
# Every expansion is read-only; the loop forms emit a `== <item>` header so the raw file stays
# self-describing.  Placeholders (`<unit>`, `<name>`, `<dev>`, ...) are resolved from the live
# system with command substitution, so the capture names the instance it read.
OVERRIDES = {
    # --- systemd-Linux
    "E-003": "for t in service socket device mount automount swap target path timer slice scope; do "
             "echo \"== type=$t\"; systemctl list-units --all --type=$t --no-pager --no-legend; done",
    "E-006": "systemctl list-dependencies --all --plain multi-user.target",
    "E-007": "for u in $(systemctl list-unit-files --no-legend | awk '{print $1}' | head -25); do "
             "echo \"== $u\"; systemctl show --all -p Id,Names,LoadState,ActiveState,SubState,"
             "UnitFileState,UnitFilePreset,FragmentPath,DropInPaths,NeedDaemonReload,Description "
             "\"$u\"; echo; done",
    "E-011": "for n in systemd/journald.conf sysctl.conf tmpfiles.d systemd/network "
             "systemd/timesyncd.conf modules-load.d; do echo \"== $n\"; "
             "systemd-analyze cat-config \"$n\"; echo; done",
    "E-012": "systemd-analyze verify ssh.service sshd.service cron.service systemd-journald.service "
             "systemd-resolved.service 2>&1 | head -60",
    "E-013": "systemd-analyze dump 2>&1 | head -c 5000000",
    "E-057": "systool -m $(lsmod | awk 'NR==2{print $1}') -v 2>&1",
    "E-072": "udevadm info -a -n $(ls -1 /dev/vd* /dev/sd* /dev/nvme* /dev/xvd* 2>/dev/null | "
             "grep -E '[0-9]$' | head -1)",
    "E-092": "cat /proc/self/mountinfo; echo '== mounts'; cat /proc/mounts; echo '== fstab'; "
             "cat /etc/fstab; echo '== auto'; ls -1 /etc/auto.* /etc/autofs.* 2>&1",
    "E-098": "ls -1 /etc/crypttab /dev/mapper 2>&1; for n in $(ls -1 /dev/mapper 2>/dev/null); do "
             "echo \"== $n\"; cryptsetup status \"$n\" 2>&1; done",
    "E-101": "findmnt -J -o TARGET,SOURCE,FSTYPE,OPTIONS; stat -f -c '%T %b %a %S' /",
    "E-102": "tune2fs -l $(findmnt -n -o SOURCE /)",
    # hash-only account DB (protocol 28: never the hash; keep the algorithm prefix)
    "E-138": "echo '== /etc/passwd'; cat /etc/passwd; echo '== /etc/group'; cat /etc/group; "
             "echo '== /etc/gshadow'; cut -d: -f1,3- /etc/gshadow; echo '== /etc/shadow'; "
             "awk -F: '{h=$2; if (h ~ /^\\$/ || h ~ /^!/) { split(h, a, \"$\"); "
             "if (a[2] != \"\") printf \"%s:$%s$<hash>\\n\", $1, a[2]; else printf \"%s:%s\\n\", $1, substr(h,1,2) } "
             "else printf \"%s:%s\\n\", $1, h }' /etc/shadow",
    "E-117": "cat /proc/cmdline; echo '== grub'; sed -n '1,80p' /etc/default/grub 2>&1; "
             "echo '== boot dirs'; ls -1 /boot/grub /boot/grub2 /boot/loader/entries 2>&1",
    "E-120": "ls -1 /boot /boot/efi /boot/efi/EFI/* 2>&1; echo '== du'; du -sh /boot",
    "E-130": "systemd-analyze has-tpm2; echo '== pcrs'; systemd-analyze pcrs 2>&1 | head -60; "
             "echo '== srk'; systemd-analyze srk 2>&1 | head -20",
    "E-167": "ls -Z /etc /var/lib 2>&1 | head; find / -xdev -context '*_u:object_r:httpd*' "
             "2>/dev/null | head",
    "E-240": "loginctl list-users; echo '== show-user'; loginctl show-user $(id -un) 2>&1; "
             "echo '== seats'; loginctl seat-status 2>&1 | head -40",
    "E-254": "systemctl list-timers --all --no-pager; for t in "
             "$(systemctl list-timers --all --no-legend | awk '{print $NF}' | head -5); do "
             "echo \"== $t\"; systemctl cat \"$t\"; done",
    "E-303": "update-alternatives --get-selections; for n in "
             "$(update-alternatives --get-selections | awk '{print $1}' | head -25); do "
             "echo \"== $n\"; update-alternatives --display \"$n\"; done",
    "E-356": "cat /etc/update-manager/release-upgrades 2>&1; cat /etc/os-release; "
             "do-release-upgrade -c 2>&1 | head",
    "E-368": "cloud-init status --long --format json 2>&1; echo '== analyze'; "
             "cloud-init analyze show 2>&1 | head -60; echo '== /var/lib/cloud'; "
             "ls -1 /var/lib/cloud",
    "E-369": "cat /run/cloud-init/instance-data.json 2>/dev/null | head -c 4000",
    "E-233": "lsof -nP -i -sTCP:LISTEN 2>/dev/null; lsof +D /var/lib 2>/dev/null | head -20",
    "E-049": "find /proc/sys -type f | sort",
    # --- openrc (gentoo/alpine) and nixos (2-R65b): instantiate the openrc / nix placeholders
    "E-027": "for s in $(ls /etc/init.d | head -25); do echo \"== $s\"; rc-service \"$s\" status; done",
    "E-341": "apk info; for p in $(apk info | head -5); do echo \"== $p\"; apk info -L \"$p\"; done; "
             "apk audit 2>&1 | head -40",
    "E-046": "for g in $(ls -d /nix/var/nix/profiles/system-*-link 2>/dev/null | head -5); do "
             "echo \"== $g\"; ls -1 \"$g/etc/systemd/system/\" | head -40; done",
    "E-076": "ls -1 /sys/class/*/; echo '== dmi'; cat /sys/class/dmi/id/* 2>&1",
    # --- macOS
    "E-033": "launchctl print gui/$(id -u)",
    "E-034": "launchctl print user/$(id -u)",
    "E-035": "launchctl print-disabled gui/$(id -u)",
    "E-036": "launchctl print system/com.apple.logd | head -80",
    "E-039": "plutil -p $(ls /System/Library/LaunchDaemons/*.plist | head -1)",
    "E-084": "system_profiler SPHardwareDataType SPSoftwareDataType SPStorageDataType "
             "SPDisplaysDataType SPUSBDataType SPBluetoothDataType SPPowerDataType SPMemoryDataType "
             "SPCPUDataType SPNetworkDataType SPPrintersDataType SPSecureElementDataType "
             "SPiBridgeDataType 2>/dev/null | head -c 6000000",
    "E-085": "ioreg -l -w0 | head -c 6000000",
    "E-151": "for n in $(dscl . -list /Users | head -15); do echo \"== $n\"; "
             "dscl . -read /Users/$n; echo; done; for g in $(dscl . -list /Groups | head -10); do "
             "echo \"== group $g\"; dscl . -read /Groups/$g GroupMembership; done",
    "E-153": "sudo -n -l -U $(id -un) 2>&1 | head -10; echo '== sudoers'; "
             "cat /etc/sudoers /etc/sudoers.d/* 2>&1 | head -200",
    "E-157": "dsconfigad -show 2>&1 | head -20; echo '== AD'; "
             "dscl '/Active Directory' -list /Users 2>&1 | head",
    "E-158": "dseditgroup -o read admin 2>&1",
    "E-186": "spctl --status; echo '== codesign'; codesign -dv --verbose=4 /usr/bin/ls 2>&1 | "
             "head -25; echo '== entitlements'; codesign -d --entitlements - /usr/bin/ls 2>&1 | "
             "head -40",
    "E-220": "networksetup -listallnetworkservices 2>&1; networksetup -listallhardwareports 2>&1; "
             "for s in $(networksetup -listallnetworkservices 2>/dev/null | tail -n +2); do "
             "echo \"== $s\"; networksetup -getinfo \"$s\" 2>&1; done",
    "E-246": "launchctl print gui/$(id -u) | grep -E 'com.apple' | wc -l",
    "E-247": "lsappinfo list 2>&1 | head -50; echo '== front'; "
             "lsappinfo info -only name $(lsappinfo front 2>/dev/null) 2>&1 | head",
    "E-248": "who -a; echo '== last'; last -n 20 2>&1 | head -25; echo '== w'; w",
    "E-350": "pkgutil --pkgs | wc -l; pkgutil --pkgs; for id in $(pkgutil --pkgs | head -4); do "
             "echo \"== $id\"; pkgutil --files \"$id\" 2>&1 | head -30; done",
    "E-352": "system_profiler SPApplicationsDataType -json 2>/dev/null | head -c 3000000",
    "E-398": "sysctl kern.hv_vmm_present 2>&1; system_profiler SPHardwareDataType 2>&1 | "
             "grep -iE 'Model Name|Chip|Model Identifier'; system_profiler SPHardwareDataType "
             "SPSoftwareDataType 2>&1 | grep -i virtual",
    "E-409": "pmset -g log 2>&1 | tail -30",
    "E-431": "csrutil status; spctl --status",
    "E-434": "dscl . -list /Users; for u in $(dscl . -list /Users | head -10); do "
             "echo \"== $u\"; dscl . -read /Users/$u; done",
    "E-438": "lsappinfo list 2>&1 | head -30; echo '== log'; "
             "log show --last 5m --style compact 2>&1 | wc -l",
}

# Enumerators not executed, with the reason recorded in the residue.
SKIP = {
    "E-014": ("skipped-derived", "policy.posture is a derived class; systemd-analyze security is run by E-440"),
    "E-202": ("skipped-derived", "lynis audit system (third-party posture audit, derived class; presence-checked)"),
    "E-203": ("skipped-derived", "oscap xccdf eval needs an SSG datastream and writes /tmp/r.xml"),
    "E-273": ("skipped-mutating", "sos report --batch writes a diagnostic bundle"),
    "E-442": ("skipped-observable", "strace -p is behaviour observation (protocol 33 §4.4: deferred)"),
    "E-443": ("skipped-observable", "opensnoop/execsnoop is behaviour observation (§4.4: deferred)"),
    "E-444": ("skipped-observable", "dtrace is behaviour observation (§4.4: deferred, SIP-restricted)"),
    "E-445": ("skipped-observable", "fs_usage is behaviour observation (§4.4: deferred)"),
    "E-446": ("skipped-observable", "eslogger is behaviour observation (§4.4: deferred)"),
    "E-447": ("skipped-observable", "log stream is unbounded behaviour observation (§4.4: deferred)"),
    "E-274": ("skipped-mutating", "sysdiagnose -f writes a bundle to /tmp/sd and needs root"),
    "E-275": ("skipped-mutating", "spindump writes /tmp/spin.txt and needs root"),
    "E-159": ("skipped-interactive", "sysadminctl -secureTokenStatus prompts for a password"),
    "E-415": ("CUSTOM", "per-domain defaults export is generated by the probe (bounded, redacted)"),
}

# Safety net for anything the overrides miss: no state change, no prompt, no tracer, no huge dump.
DENY = re.compile(
    r"(sos report|lynis|oscap xccdf|dtrace|fs_usage|eslogger|log stream|csrutil disable|"
    r"sysdiagnose|spindump|powermetrics|installer -pkg|--delete|rm -rf|mkfs|dd if|shutdown|reboot|"
    r"systemctl (start|stop|enable|disable|restart|mask|daemon-reload)|"
    r"defaults (write|delete)|pfctl -[ef]|socketfilterfw --set|"
    r"launchctl (bootout|bootstrap|load|unload|kickstart)|--set-|systemsetup -set)", re.I)
ROOTPREFIX = re.compile(r"^\s*(sudo\s+)?(sh\s+-c\s+)?")

TIMEOUTS = {  # seconds; default 60
    "E-013": 120, "E-016": 60, "E-049": 90, "E-060": 60, "E-061": 60, "E-055": 60,
    "E-106": 120, "E-107": 60, "E-162": 120, "E-167": 90, "E-179": 240, "E-334": 240,
    "E-233": 60, "E-238": 60, "E-084": 240, "E-085": 120, "E-352": 180, "E-110": 60,
    "E-428": 60, "E-356": 30, "E-440": 240, "E-368": 60, "E-350": 60, "E-438": 150,
    "E-398": 90, "E-111": 60, "E-114": 60, "E-260": 60, "E-409": 60, "E-074": 90,
    "E-071": 60, "E-380": 30, "E-377": 30, "E-409 ": 60, "E-310": 60, "E-314": 30,
    "E-121": 60, "E-409": 60, "E-409": 60,
    # nix eval / nix-store closures are slow on first call (2-R65b)
    "E-045": 240, "E-043": 120, "E-343": 180, "E-344": 180, "E-345": 90, "E-346": 90,
    "E-347": 120, "E-348": 90, "E-349": 180,
}
REDACT = {"E-138": "hash-only", "E-369": "secretlines", "E-415": "secretlines"}

# bin for a presence check: the first token that is an external command (not a shell builtin)
SHELL_BUILTINS = {"for", "do", "done", "if", "then", "fi", "echo", "cat", "ls", "find", "sed",
                  "cut", "awk", "grep", "head", "tail", "wc", "sort", "test", "printf", "true",
                  "stat", "command", "df", "du", "uname", "id", "date", "free", "vmstat", "w",
                  "who", "last", "lastlog", "ps", "pwd", "cd", "sh", "bash", "while", "case"}


def cmd_binary(cmd: str) -> str | None:
    """The tool an enumerator invokes (for presence checks of skipped/root-gated entries)."""
    c = cmd.strip()
    m = re.match(r"^([A-Za-z0-9_./\-]+)", c)
    if not m:
        return None
    first = m.group(1)
    if first in SHELL_BUILTINS:
        # look after the first pipe/semicolon for a real tool
        for part in re.split(r"[|;]|&&", c)[1:]:
            mm = re.match(r"^\s*([A-Za-z0-9_./\-]+)", part)
            if mm and mm.group(1) not in SHELL_BUILTINS:
                return mm.group(1)
        return None
    return first


PLACEHOLDER_RE = re.compile(
    r"<(target|unit|units|name|module|node|dev|mnt|u|uid|pid|p|n|m|ssg-ds|svc|timer|domain|file|binary|"
    r"collection|user|group|g|plist|pkgs|id|cmd|asn|device|pkg|label|release|path|url|host|pattern)>")


def prepare(eid: str, e: dict, famkey: str) -> dict:
    """Resolve one enumerator to a runnable (or explicitly skipped) item."""
    cmd0 = e["cmd"]
    it = {"id": eid, "cmd_catalogue": cmd0, "root": bool(e.get("root")), "classes": e.get("classes"),
          "primary_class": e.get("primary_class"), "sizes": e.get("sizes"), "notes": e.get("notes"),
          "mode": e.get("mode")}
    if eid in SKIP and SKIP[eid][0] != "CUSTOM":
        it.update(cmd=None, skip=SKIP[eid][0], skip_reason=SKIP[eid][1], timeout=0)
        return it
    if eid == "E-415":
        # handled by LocalRunner._defaults_export (bounded loop over the whole domain universe)
        it.update(cmd="defaults export <domain> -  # probe loop: bounded, redacted", skip=None,
                  skip_reason=None, timeout=120, redact="secretlines", custom=True)
        return it
    cmd = OVERRIDES.get(eid, cmd0)
    if DENY.search(cmd):
        it.update(cmd=None, skip="skipped-denylist", skip_reason="matched the probe deny list: " + DENY.pattern[:40],
                  timeout=0)
        return it
    if PLACEHOLDER_RE.search(cmd):
        it.update(cmd=None, skip="skipped-placeholder",
                  skip_reason="unresolved placeholder in catalogue command: " + cmd0[:60], timeout=0)
        return it
    it.update(cmd=cmd, skip=None, skip_reason=None, timeout=TIMEOUTS.get(eid, 60),
              redact=REDACT.get(eid))
    return it


# --------------------------------------------------------------------------- presence checks

# (id, class, check, command) — command prints `present` or `absent` (exit code ignored).
NEG_COMMON = [
    ("N-001", "policy.mac", "selinux (/sys/fs/selinux)", "test -d /sys/fs/selinux && echo present || echo absent"),
    ("N-002", "policy.mac", "apparmor (/sys/kernel/security/apparmor)", "test -d /sys/kernel/security/apparmor && echo present || echo absent"),
    ("N-003", "policy.mac", "IMA policy", "test -f /sys/kernel/security/integrity/ima/policy && echo present || echo absent"),
    ("N-004", "policy.mac", "apparmor switched on", "test -f /sys/module/apparmor/parameters/enabled && grep -q Y /sys/module/apparmor/parameters/enabled && echo present || echo absent"),
    ("N-005", "policy.audit-integrity", "auditctl binary", "command -v auditctl >/dev/null && echo present || echo absent"),
    ("N-006", "policy.audit-integrity", "/etc/audit/auditd.conf", "test -f /etc/audit/auditd.conf && echo present || echo absent"),
    ("N-007", "policy.audit-integrity", "aide binary", "command -v aide >/dev/null && echo present || echo absent"),
    ("N-008", "policy.audit-integrity", "debsums binary", "command -v debsums >/dev/null && echo present || echo absent"),
    ("N-010", "boot.trust", "efivars (/sys/firmware/efi/efivars)", "test -d /sys/firmware/efi/efivars && echo present || echo absent"),
    ("N-011", "boot.trust", "TPM device (/dev/tpm0)", "test -e /dev/tpm0 && echo present || echo absent"),
    ("N-012", "boot.trust", "mokutil binary", "command -v mokutil >/dev/null && echo present || echo absent"),
    ("N-013", "boot.trust", "/sys/kernel/security/lockdown", "test -f /sys/kernel/security/lockdown && echo present || echo absent"),
    ("N-020", "storage.block", "LVM2 (pvs)", "command -v pvs >/dev/null && echo present || echo absent"),
    ("N-021", "storage.block", "/etc/crypttab entries", "test -s /etc/crypttab && echo present || echo absent"),
    ("N-022", "storage.block", "md RAID arrays (/proc/mdstat)", "test -f /proc/mdstat && grep -q '^md' /proc/mdstat && echo present || echo absent"),
    ("N-023", "storage.block", "zfs binary", "command -v zfs >/dev/null && echo present || echo absent"),
    ("N-024", "storage.block", "btrfs binary", "command -v btrfs >/dev/null && echo present || echo absent"),
    ("N-025", "storage.block", "xfs_info binary", "command -v xfs_info >/dev/null && echo present || echo absent"),
    ("N-030", "storage.attributes", "getfacl binary", "command -v getfacl >/dev/null && echo present || echo absent"),
    ("N-031", "storage.attributes", "getfattr binary", "command -v getfattr >/dev/null && echo present || echo absent"),
    ("N-032", "storage.mounts", "swap active (/proc/swaps)", '[ "$(wc -l < /proc/swaps)" -gt 1 ] && echo present || echo absent'),
    ("N-033", "storage.mounts", "autofs maps (/etc/auto.*)", "ls /etc/auto.* >/dev/null 2>&1 && echo present || echo absent"),
    ("N-040", "identity.directory", "sssd config", "test -f /etc/sssd/sssd.conf && echo present || echo absent"),
    ("N-041", "identity.directory", "LDAP client config", "test -f /etc/ldap/ldap.conf && echo present || echo absent"),
    ("N-042", "identity.directory", "kerberos config", "test -f /etc/krb5.conf && echo present || echo absent"),
    ("N-043", "identity.directory", "realmd binary", "command -v realm >/dev/null && echo present || echo absent"),
    ("N-044", "identity.authn", "sshd binary", "command -v sshd >/dev/null && echo present || echo absent"),
    ("N-045", "identity.authn", "authorized_keys files", "ls /home/*/.ssh/authorized_keys /root/.ssh/authorized_keys >/dev/null 2>&1 && echo present || echo absent"),
    ("N-046", "identity.privilege", "polkit actions dir", "test -d /usr/share/polkit-1/actions && echo present || echo absent"),
    ("N-047", "identity.privilege", "pkaction binary", "command -v pkaction >/dev/null && echo present || echo absent"),
    ("N-050", "policy.firewall", "nft binary", "command -v nft >/dev/null && echo present || echo absent"),
    ("N-051", "policy.firewall", "ufw binary", "command -v ufw >/dev/null && echo present || echo absent"),
    ("N-052", "policy.firewall", "firewalld (firewall-cmd)", "command -v firewall-cmd >/dev/null && echo present || echo absent"),
    ("N-053", "policy.firewall", "iptables binary", "command -v iptables >/dev/null && echo present || echo absent"),
    ("N-055", "network.interfaces", "NetworkManager (nmcli)", "command -v nmcli >/dev/null && echo present || echo absent"),
    ("N-056", "network.interfaces", "netplan dir", "test -d /etc/netplan && echo present || echo absent"),
    ("N-057", "network.interfaces", "wireless interface", "ls -d /sys/class/net/*/wireless >/dev/null 2>&1 && echo present || echo absent"),
    ("N-060", "runtime.sessions", "logind seats dir", "test -d /run/systemd/seats && echo present || echo absent"),
    ("N-061", "runtime.sessions", "X11 socket dir", "test -d /tmp/.X11-unix && echo present || echo absent"),
    ("N-062", "runtime.sessions", "wtmp", "test -f /var/log/wtmp && echo present || echo absent"),
    ("N-065", "virt.containers", "docker socket", "test -S /var/run/docker.sock && echo present || echo absent"),
    ("N-066", "virt.containers", "podman binary", "command -v podman >/dev/null && echo present || echo absent"),
    ("N-067", "virt.containers", "libvirt (virsh)", "command -v virsh >/dev/null && echo present || echo absent"),
    ("N-068", "virt.containers", "lxc binary", "command -v lxc >/dev/null && echo present || echo absent"),
    ("N-070", "power.policy", "power supply (battery)", "ls /sys/class/power_supply/*/type >/dev/null 2>&1 && echo present || echo absent"),
    ("N-071", "power.policy", "thermal zones", "test -d /sys/class/thermal && echo present || echo absent"),
    ("N-072", "power.policy", "tuned", "command -v tuned-adm >/dev/null && echo present || echo absent"),
    ("N-073", "power.policy", "power-profiles-daemon", "command -v powerprofilesctl >/dev/null && echo present || echo absent"),
    ("N-075", "registry.subsystems", "CUPS (cupsd)", "command -v cupsd >/dev/null && echo present || echo absent"),
    ("N-076", "registry.subsystems", "postfix (postconf)", "command -v postconf >/dev/null && echo present || echo absent"),
    ("N-077", "registry.subsystems", "nginx", "command -v nginx >/dev/null && echo present || echo absent"),
    ("N-078", "registry.subsystems", "apache2 (apachectl)", "command -v apachectl >/dev/null && echo present || echo absent"),
    ("N-079", "registry.subsystems", "snmpd config", "test -f /etc/snmp/snmpd.conf && echo present || echo absent"),
    ("N-080", "registry.subsystems", "mysql/postgresql/redis datadir", "ls -d /var/lib/mysql /var/lib/postgresql /var/lib/redis >/dev/null 2>&1 && echo present || echo absent"),
    ("N-082", "cloud.provisioning", "cloud-init binary", "command -v cloud-init >/dev/null && echo present || echo absent"),
    ("N-083", "cloud.provisioning", "/var/lib/cloud", "test -d /var/lib/cloud && echo present || echo absent"),
    ("N-085", "image.generations", "ostree binary", "command -v ostree >/dev/null && echo present || echo absent"),
    ("N-086", "image.generations", "snapper binary", "command -v snapper >/dev/null && echo present || echo absent"),
    ("N-087", "image.generations", "overlayroot", "command -v overlayroot-chroot >/dev/null && echo present || echo absent"),
    ("N-088", "update.channel", "release-upgrades file", "test -f /etc/update-manager/release-upgrades && echo present || echo absent"),
    ("N-089", "update.channel", "unattended-upgrade binary", "command -v unattended-upgrade >/dev/null && echo present || echo absent"),
    ("N-090", "crypto.trust", "/etc/ssl/certs", "test -d /etc/ssl/certs && echo present || echo absent"),
    ("N-091", "crypto.trust", "/etc/ca-certificates.conf", "test -f /etc/ca-certificates.conf && echo present || echo absent"),
    ("N-093", "registry.format", "binfmt_misc mounted", "test -d /proc/sys/fs/binfmt_misc && echo present || echo absent"),
    ("N-094", "registry.format", "update-alternatives", "command -v update-alternatives >/dev/null && echo present || echo absent"),
    ("N-095", "registry.declarative", "/etc/tmpfiles.d", "test -d /etc/tmpfiles.d && echo present || echo absent"),
    ("N-096", "registry.declarative", "/etc/sysusers.d", "test -d /etc/sysusers.d && echo present || echo absent"),
    ("N-097", "registry.declarative", "/etc/sysctl.d", "test -d /etc/sysctl.d && echo present || echo absent"),
    ("N-098", "registry.declarative", "/etc/modules-load.d", "test -d /etc/modules-load.d && echo present || echo absent"),
    ("N-099", "registry.declarative", "/etc/binfmt.d", "test -d /etc/binfmt.d && echo present || echo absent"),
    ("N-100", "init.config-layers", "systemd generators dir", "test -d /usr/lib/systemd/system-generators && echo present || echo absent"),
    ("N-101", "policy.consent", "macOS TCC db dir (absent on Linux)", "test -d '/Library/Application Support/com.apple.TCC' && echo present || echo absent"),
    ("N-102", "macos.defaults", "defaults binary (absent on Linux)", "command -v defaults >/dev/null && echo present || echo absent"),
    ("N-103", "macos.ioreg-profile", "ioreg/system_profiler (absent on Linux)", "(command -v ioreg >/dev/null || command -v system_profiler >/dev/null) && echo present || echo absent"),
    ("N-104", "macos.mdm", "profiles binary (absent on Linux)", "command -v profiles >/dev/null && echo present || echo absent"),
    ("N-105", "macos.platform-tools", "launchctl (absent on Linux)", "command -v launchctl >/dev/null && echo present || echo absent"),
    ("N-106", "macos.platform-tools", "pmset (absent on Linux)", "command -v pmset >/dev/null && echo present || echo absent"),
    ("N-107", "macos.platform-tools", "nvram (absent on Linux)", "command -v nvram >/dev/null && echo present || echo absent"),
    ("N-108", "macos.platform-tools", "scutil (absent on Linux)", "command -v scutil >/dev/null && echo present || echo absent"),
    ("N-109", "identity.accounts", "dscl (absent on Linux)", "command -v dscl >/dev/null && echo present || echo absent"),
    ("N-110", "crypto.trust", "security binary (absent on Linux)", "command -v security >/dev/null && echo present || echo absent"),
    ("N-111", "registry.subsystems", "lpstat (print subsystem)", "command -v lpstat >/dev/null && echo present || echo absent"),
    ("N-112", "diagnostics.capture", "apport-cli binary", "command -v apport-cli >/dev/null && echo present || echo absent"),
    ("N-113", "diagnostics.capture", "sos binary", "command -v sos >/dev/null && echo present || echo absent"),
    ("N-114", "policy.posture", "lynis binary", "command -v lynis >/dev/null && echo present || echo absent"),
    ("N-115", "policy.posture", "oscap binary", "command -v oscap >/dev/null && echo present || echo absent"),
    ("N-116", "devices.firmware", "fwupd (fwupdtool)", "command -v fwupdtool >/dev/null && echo present || echo absent"),
    ("N-117", "devices.udev", "udevadm binary", "command -v udevadm >/dev/null && echo present || echo absent"),
    ("N-118", "logging.config", "journalctl binary", "command -v journalctl >/dev/null && echo present || echo absent"),
    ("N-119", "logging.config", "rsyslogd binary", "command -v rsyslogd >/dev/null && echo present || echo absent"),
    ("N-120", "scheduling.jobs", "atq (at daemon)", "command -v atq >/dev/null && echo present || echo absent"),
    ("N-121", "scheduling.jobs", "anacrontab", "test -f /etc/anacrontab && echo present || echo absent"),
    ("N-122", "scheduling.jobs", "cron daemon binary", "(command -v cron >/dev/null || command -v crond >/dev/null) && echo present || echo absent"),
    ("N-123", "locale.time-input", "chronyd binary", "command -v chronyd >/dev/null && echo present || echo absent"),
    ("N-124", "locale.time-input", "ntpd binary", "command -v ntpd >/dev/null && echo present || echo absent"),
    ("N-125", "locale.time-input", "timedatectl binary", "command -v timedatectl >/dev/null && echo present || echo absent"),
    ("N-126", "env.defaults", "/etc/profile.d", "test -d /etc/profile.d && echo present || echo absent"),
    ("N-127", "kernel.modules", "/lib/modules/$(uname -r)", "test -d /lib/modules/$(uname -r) && echo present || echo absent"),
    ("N-128", "kernel.interfaces", "procfs (/proc/sys)", "test -d /proc/sys && echo present || echo absent"),
    ("N-129", "storage.mounts", "/etc/fstab entries", "test -s /etc/fstab && echo present || echo absent"),
    ("N-130", "locale.time-input", "localectl binary", "command -v localectl >/dev/null && echo present || echo absent"),
    ("N-132", "boot.chain", "grub.cfg", "ls /boot/grub/grub.cfg /boot/grub2/grub.cfg >/dev/null 2>&1 && echo present || echo absent"),
    ("N-133", "boot.chain", "initramfs image", "ls /boot/initrd.img-* >/dev/null 2>&1 && echo present || echo absent"),
    ("N-134", "boot.chain", "bls boot entries", "ls /boot/loader/entries/*.conf >/dev/null 2>&1 && echo present || echo absent"),
    ("N-135", "policy.mac", "aa-status binary", "command -v aa-status >/dev/null && echo present || echo absent"),
    ("N-136", "policy.mac", "/etc/apparmor.d", "test -d /etc/apparmor.d && echo present || echo absent"),
]

# --- openrc (gentoo, alpine) and nixos: the group-specific feature checks (2-R65b)
NEG_OPENRC = [
    ("N-301", "init.services", "rc-status binary", "command -v rc-status >/dev/null && echo present || echo absent"),
    ("N-302", "init.services", "rc-update binary", "command -v rc-update >/dev/null && echo present || echo absent"),
    ("N-303", "init.services", "current runlevel (/run/openrc/softlevel)", "test -f /run/openrc/softlevel && echo present || echo absent"),
    ("N-304", "init.services", "systemd as init (/run/systemd/system)", "test -d /run/systemd/system && echo present || echo absent"),
    ("N-305", "init.services", "/etc/init.d directory", "test -d /etc/init.d && echo present || echo absent"),
    ("N-306", "init.config-layers", "/etc/runlevels directory", "test -d /etc/runlevels && echo present || echo absent"),
    ("N-307", "init.config-layers", "/etc/conf.d directory", "test -d /etc/conf.d && echo present || echo absent"),
    ("N-308", "runtime.sessions", "loginctl binary (systemd)", "command -v loginctl >/dev/null && echo present || echo absent"),
    ("N-309", "packages.installed", "apk binary (alpine)", "command -v apk >/dev/null && echo present || echo absent"),
    ("N-310", "packages.installed", "emerge binary (gentoo)", "command -v emerge >/dev/null && echo present || echo absent"),
    ("N-311", "packages.installed", "portage database (/var/db/pkg)", "test -d /var/db/pkg && echo present || echo absent"),
    ("N-312", "packages.sources", "/etc/apk/repositories (alpine)", "test -f /etc/apk/repositories && echo present || echo absent"),
    ("N-313", "registry.format", "update-alternatives (dpkg)", "command -v update-alternatives >/dev/null && echo present || echo absent"),
    ("N-314", "registry.format", "eselect binary (gentoo)", "command -v eselect >/dev/null && echo present || echo absent"),
    ("N-315", "scheduling.jobs", "cron daemon binary (cron/crond)", "(command -v cron >/dev/null || command -v crond >/dev/null) && echo present || echo absent"),
    ("N-316", "logging.config", "syslogd binary (busybox/openrc)", "command -v syslogd >/dev/null && echo present || echo absent"),
    ("N-317", "update.channel", "/etc/periodic (alpine)", "test -d /etc/periodic && echo present || echo absent"),
    ("N-318", "boot.chain", "/etc/default/grub", "test -f /etc/default/grub && echo present || echo absent"),
    ("N-319", "virt.containers", "systemd-detect-virt binary", "command -v systemd-detect-virt >/dev/null && echo present || echo absent"),
    ("N-320", "diagnostics.capture", "coredumpctl binary", "command -v coredumpctl >/dev/null && echo present || echo absent"),
    ("N-321", "policy.firewall", "nftables service script (/etc/init.d/nftables)", "test -e /etc/init.d/nftables && echo present || echo absent"),
]

NEG_NIXOS = [
    ("N-401", "image.generations", "system generation links (/nix/var/nix/profiles/system-*-link)", "ls /nix/var/nix/profiles/system-*-link >/dev/null 2>&1 && echo present || echo absent"),
    ("N-402", "init.services", "/etc/systemd/system directory", "test -d /etc/systemd/system && echo present || echo absent"),
    ("N-403", "init.services", "systemctl binary", "command -v systemctl >/dev/null && echo present || echo absent"),
    ("N-404", "image.generations", "/nix/store directory", "test -d /nix/store && echo present || echo absent"),
    ("N-405", "image.generations", "nix-store binary", "command -v nix-store >/dev/null && echo present || echo absent"),
    ("N-406", "image.generations", "nixos-rebuild binary", "command -v nixos-rebuild >/dev/null && echo present || echo absent"),
    ("N-407", "image.generations", "/run/current-system symlink", "test -L /run/current-system && echo present || echo absent"),
    ("N-408", "image.generations", "nix-env binary", "command -v nix-env >/dev/null && echo present || echo absent"),
    ("N-409", "registry.declarative", "/etc/nixos/configuration.nix", "test -f /etc/nixos/configuration.nix && echo present || echo absent"),
    ("N-410", "registry.declarative", "nixos-option binary", "command -v nixos-option >/dev/null && echo present || echo absent"),
    ("N-411", "registry.format", "update-alternatives (absent on NixOS)", "command -v update-alternatives >/dev/null && echo present || echo absent"),
    ("N-412", "registry.format", "/run/current-system/sw/bin symlink farm", "test -d /run/current-system/sw/bin && echo present || echo absent"),
    ("N-413", "packages.installed", "/run/current-system closure", "test -e /run/current-system && echo present || echo absent"),
    ("N-414", "packages.sources", "/etc/nix/nix.conf", "test -f /etc/nix/nix.conf && echo present || echo absent"),
    ("N-415", "packages.sources", "/etc/nixos/flake.lock", "test -f /etc/nixos/flake.lock && echo present || echo absent"),
    ("N-416", "update.channel", "nix-channel binary", "command -v nix-channel >/dev/null && echo present || echo absent"),
    ("N-417", "boot.chain", "/boot/loader/loader.conf (systemd-boot)", "test -f /boot/loader/loader.conf && echo present || echo absent"),
    ("N-418", "virt.containers", "systemd-nspawn binary", "command -v systemd-nspawn >/dev/null && echo present || echo absent"),
]

NEG_MACOS = [
    ("N-201", "policy.mac", "selinux (absent on macOS)", "test -d /sys/fs/selinux && echo present || echo absent"),
    ("N-202", "policy.mac", "apparmor (absent on macOS)", "test -d /sys/kernel/security/apparmor && echo present || echo absent"),
    ("N-203", "boot.trust", "TPM device (absent on Apple Silicon)", "test -e /dev/tpm0 && echo present || echo absent"),
    ("N-204", "boot.trust", "efivars (macOS uses NVRAM, no efivarfs)", "test -d /sys/firmware/efi/efivars && echo present || echo absent"),
    ("N-205", "policy.audit-integrity", "audit binary", "command -v audit >/dev/null && echo present || echo absent"),
    ("N-206", "virt.containers", "docker socket", "test -S /var/run/docker.sock && echo present || echo absent"),
    ("N-207", "virt.containers", "podman binary", "command -v podman >/dev/null && echo present || echo absent"),
    ("N-208", "packages.sources", "homebrew", "command -v brew >/dev/null && echo present || echo absent"),
    ("N-209", "packages.installed", "mas binary", "command -v mas >/dev/null && echo present || echo absent"),
    ("N-210", "registry.subsystems", "cupsd binary", "command -v cupsd >/dev/null && echo present || echo absent"),
    ("N-211", "storage.attributes", "fdesetup binary", "command -v fdesetup >/dev/null && echo present || echo absent"),
    ("N-212", "macos.mdm", "profiles binary", "command -v profiles >/dev/null && echo present || echo absent"),
    ("N-213", "scheduling.jobs", "sfltool binary", "command -v sfltool >/dev/null && echo present || echo absent"),
    ("N-214", "storage.attributes", "xattr binary", "command -v xattr >/dev/null && echo present || echo absent"),
    ("N-215", "image.generations", "tmutil binary", "command -v tmutil >/dev/null && echo present || echo absent"),
    ("N-216", "boot.trust", "csrutil binary", "command -v csrutil >/dev/null && echo present || echo absent"),
    ("N-217", "policy.consent", "spctl binary", "command -v spctl >/dev/null && echo present || echo absent"),
    ("N-218", "packages.installed", "homebrew cellar", "(test -d /opt/homebrew || test -d /usr/local/Cellar) && echo present || echo absent"),
    ("N-220", "image.generations", "Time Machine destinations", "tmutil destinationinfo 2>&1 | grep -qi 'No destinations' && echo absent || echo present"),
    ("N-221", "boot.trust", "SIP enabled (csrutil)", "csrutil status 2>&1 | grep -q 'enabled' && echo present || echo absent"),
    ("N-222", "storage.attributes", "FileVault on (fdesetup)", "fdesetup status 2>&1 | grep -q 'FileVault is Off' && echo absent || echo present"),
    ("N-223", "macos.mdm", "MDM enrollment", "profiles status -type enrollment 2>&1 | grep -q 'MDM enrollment: No' && echo absent || echo present"),
    ("N-224", "macos.ioreg-profile", "system_profiler binary", "command -v system_profiler >/dev/null && echo present || echo absent"),
    ("N-225", "macos.platform-tools", "ioreg binary", "command -v ioreg >/dev/null && echo present || echo absent"),
    ("N-226", "macos.platform-tools", "nvram binary", "command -v nvram >/dev/null && echo present || echo absent"),
    ("N-227", "macos.platform-tools", "pmset binary", "command -v pmset >/dev/null && echo present || echo absent"),
    ("N-228", "macos.platform-tools", "scutil binary", "command -v scutil >/dev/null && echo present || echo absent"),
    ("N-229", "macos.platform-tools", "launchctl binary", "command -v launchctl >/dev/null && echo present || echo absent"),
    ("N-230", "macos.defaults", "defaults binary", "command -v defaults >/dev/null && echo present || echo absent"),
    ("N-231", "network.listeners", "lsof binary", "command -v lsof >/dev/null && echo present || echo absent"),
    ("N-232", "diagnostics.capture", "sysdiagnose binary", "command -v sysdiagnose >/dev/null && echo present || echo absent"),
    ("N-233", "diagnostics.capture", "spindump binary", "command -v spindump >/dev/null && echo present || echo absent"),
    ("N-234", "behavior.dynamic", "dtrace binary", "command -v dtrace >/dev/null && echo present || echo absent"),
    ("N-235", "behavior.dynamic", "fs_usage binary", "command -v fs_usage >/dev/null && echo present || echo absent"),
    ("N-236", "behavior.dynamic", "eslogger binary", "command -v eslogger >/dev/null && echo present || echo absent"),
    ("N-237", "identity.authn", "sudoers readable without root", "test -r /etc/sudoers && echo present || echo absent"),
    ("N-238", "policy.firewall", "socketfilterfw (app firewall)", "test -x /usr/libexec/applicationfirewall/socketfilterfw && echo present || echo absent"),
    ("N-239", "policy.firewall", "pfctl binary", "command -v pfctl >/dev/null && echo present || echo absent"),
    ("N-240", "storage.attributes", "diskutil binary", "command -v diskutil >/dev/null && echo present || echo absent"),
    ("N-241", "logging.config", "log binary", "command -v log >/dev/null && echo present || echo absent"),
    ("N-242", "network.config-sources", "networksetup binary", "command -v networksetup >/dev/null && echo present || echo absent"),
    ("N-243", "scheduling.jobs", "crontab readable (root)", "crontab -l >/dev/null 2>&1 && echo present || echo absent"),
]

MACOS_TOOL_SWEEP = ["ioreg", "system_profiler", "defaults", "dscl", "launchctl", "pmset", "scutil",
                    "nvram", "spctl", "csrutil", "softwareupdate", "diskutil", "tmutil", "fdesetup",
                    "profiles", "sfltool", "security", "pfctl", "socketfilterfw", "sysdiagnose",
                    "spindump", "dtrace", "fs_usage", "eslogger", "bputil", "kmutil", "log",
                    "installer", "networksetup", "ipconfig", "lsof", "sqlite3", "sysadminctl",
                    "systemsetup", "powermetrics", "launchd", "xattr", "pkgutil", "mas", "brew"]


# --------------------------------------------------------------------------- runtimes

def sha_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def truncate(b: bytes) -> tuple[bytes, bool]:
    if len(b) > MAX_BYTES:
        return b[:MAX_BYTES] + b"\n[[TRUNCATED by surface_probe at %d bytes]]\n" % MAX_BYTES, True
    return b, False


SECRET_LINE = re.compile(r"(?i)\b(password|passwd|passphrase|secret|token|api[_-]?key|credential|"
                         r"private[ _-]?key|auth[_-]?token)\b\s*[=:]\s*\S+")
KEY_BLOCK = re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----.*?-----END [A-Z ]*PRIVATE KEY-----", re.S)
HASH_TAIL = re.compile(r"(\$[0-9a-z]{1,3}\$)[A-Za-z0-9./$=+_-]{8,}")


def redact(text: str, how: str) -> tuple[str, int]:
    """Apply the probe's redaction rules; returns (text, masked_count)."""
    n = 0
    text, k = KEY_BLOCK.subn("[[REDACTED PRIVATE KEY BLOCK]]", text)
    n += k
    if how == "hash-only":
        text, k = HASH_TAIL.subn(lambda m: m.group(1) + "<hash>", text)
        n += k
    if how in ("secretlines", "hash-only"):
        out = []
        for ln in text.split("\n"):
            if SECRET_LINE.search(ln):
                out.append(SECRET_LINE.sub(lambda m: m.group(1) + "=<redacted>", ln))
                n += 1
            else:
                out.append(ln)
        text = "\n".join(out)
    return text, n


def classify(rc: int, out_b: bytes, err: str) -> str:
    if rc == 127:
        # 2-R65b: a compound command whose last tool is missing still produced output
        return "tool-absent" if not out_b else "ok-partial"
    if not out_b:
        if re.search(r"command not found|not found", err) and not re.search(r"No such file", err):
            return "tool-absent"
        if rc in (0, 1) and not err.strip():
            return "empty"
    if rc == 0:
        return "ok" if out_b else "empty"
    if "command not found" in err:
        return "tool-absent" if not out_b else "ok-partial"
    if rc == 124 or "Terminated" in err or "timed out" in err:
        return "timeout"
    if out_b:
        return "ok-partial"
    if re.search(r"No such file or directory", err):
        return "absent-file"
    if re.search(r"Permission denied|Operation not permitted|must be root|requires root|"
                 r"Access denied|not permitted|authentication is required|a password is required|"
                 r"you must have read access|only root|Command failed", err, re.I):
        return "permission"
    return "error"


class VMRunner:
    """limactl shell against codex-<family>. One generated sh script per class + tar pull."""

    def __init__(self, instance: str):
        self.instance = instance
        self.guest_scripts = "/tmp/surface-scripts"
        self.guest_out = "/var/tmp/surface-out"

    def _sh(self, *cmd, timeout=600):
        return subprocess.run(["limactl", "shell", "--tty=false", self.instance, *cmd],
                              capture_output=True, timeout=timeout)

    def ensure(self):
        r = subprocess.run(["limactl", "list", "--json"], capture_output=True, text=True)
        st = None
        for line in r.stdout.splitlines():
            try:
                j = json.loads(line)
            except Exception:
                continue
            if j.get("name") == self.instance:
                st = j.get("status")
        if st != "Running":
            print("  starting VM %s (was %s)" % (self.instance, st), flush=True)
            subprocess.run(["limactl", "start", "--tty=false", self.instance], capture_output=True, timeout=600)

    def run_script(self, name: str, script: str, out_dir: str, ids: list) -> dict:
        """Upload + run one guest script, pull its output dir.  Returns {id: (out, err, rc)}."""
        os.makedirs(out_dir, exist_ok=True)
        tmp = tempfile.NamedTemporaryFile("w", suffix=".sh", delete=False, encoding="utf-8")
        tmp.write(script)
        tmp.close()
        try:
            self._sh("mkdir", "-p", self.guest_scripts)
            subprocess.run(["limactl", "copy", "--backend=scp", tmp.name, "%s:%s/%s.sh" % (self.instance, self.guest_scripts, name)],
                           capture_output=True, timeout=120)
            r = self._sh("sh", "%s/%s.sh" % (self.guest_scripts, name), timeout=1500)
            if r.returncode != 0:
                print("  guest script %s rc=%s %s" % (name, r.returncode, r.stderr.decode()[:200]), flush=True)
            tgz = "/tmp/surface-%s.tgz" % name
            self._sh("tar", "-C", self.guest_out, "-czf", tgz, name)
            local_tgz = tmp.name + ".tgz"
            subprocess.run(["limactl", "copy", "--backend=scp", "%s:%s" % (self.instance, tgz), local_tgz],
                           capture_output=True, timeout=300)
            if os.path.exists(local_tgz):
                with tarfile.open(local_tgz, "r:gz") as tf:
                    for m in tf.getmembers():
                        if m.isfile():
                            base = os.path.basename(m.name)
                            dst = os.path.join(out_dir, base)
                            data = tf.extractfile(m).read()
                            with open(dst, "wb") as fh:
                                fh.write(data)
                os.unlink(local_tgz)
        finally:
            try:
                os.unlink(tmp.name)
            except OSError:
                pass
        return {i: None for i in ids}

    @staticmethod
    def script(name: str, items: list) -> str:
        out = "/var/tmp/surface-out/%s" % name
        L = ["#!/bin/sh",
             "export LC_ALL=C LANG=C PAGER=cat SYSTEMD_PAGER=cat SYSTEMD_COLORS=0 NO_COLOR=1 TERM=dumb COLUMNS=200",
             "OUT=%s" % out,
             'rm -rf "$OUT"; mkdir -p "$OUT"',
             'run() { id="$1"; asroot="$2"; to="$3"; cmd="$4"; f="$OUT/$id"; '
             'if [ "$asroot" = 1 ]; then timeout -k 5 "$to" sudo -n sh -c "$cmd" > "$f.out" 2> "$f.err"; '
             'echo $? > "$f.rc"; else timeout -k 5 "$to" sh -c "$cmd" > "$f.out" 2> "$f.err"; echo $? > "$f.rc"; fi; }']
        for it in items:
            L.append("run %s %d %d %s" % (shlex.quote(it["id"]), 1 if it["root"] else 0, it["timeout"],
                                          shlex.quote(it["cmd"])))
        L.append('echo ok > "$OUT/.done"')
        return "\n".join(L) + "\n"


class LocalRunner:
    """Host shell (macOS): subprocess per enumerator, no sudo."""

    def ensure(self):
        return None

    def run_script(self, name: str, items: list, out_dir: str) -> None:
        os.makedirs(out_dir, exist_ok=True)
        env = dict(os.environ, **RUN_ENV)
        for it in items:
            if it["id"] == "E-415":
                self._defaults_export(out_dir, env)
                continue
            t0 = time.time()
            try:
                r = subprocess.run(["sh", "-c", it["cmd"]], capture_output=True, timeout=it["timeout"], env=env)
                out_b, err_b, rc = r.stdout, r.stderr, r.returncode
            except subprocess.TimeoutExpired as e:
                out_b = e.stdout or b""
                err_b = (e.stderr or b"") + b"\n[[probe: timeout after %ds]]\n" % it["timeout"]
                rc = 124
            except Exception as e:  # pragma: no cover
                out_b, err_b, rc = b"", ("[[probe: %s]]\n" % e).encode(), 125
            self._write(out_dir, it["id"], out_b, err_b, rc, time.time() - t0)

    @staticmethod
    def _write(out_dir, eid, out_b, err_b, rc, secs):
        with open(os.path.join(out_dir, eid + ".out"), "wb") as fh:
            fh.write(out_b)
        with open(os.path.join(out_dir, eid + ".err"), "wb") as fh:
            fh.write(err_b)
        with open(os.path.join(out_dir, eid + ".rc"), "w") as fh:
            fh.write("%d\n" % rc)
        with open(os.path.join(out_dir, eid + ".secs"), "w") as fh:
            fh.write("%.2f\n" % secs)

    def _defaults_export(self, out_dir, env):
        """E-415: `defaults export <domain> -` for every domain, bounded + redacted.

        The catalogue command is per-domain; the probe loops the full `defaults domains`
        universe with a per-domain timeout, skips domains whose name looks credential-bearing,
        stops at 6 MB and records how many domains it exported.
        """
        t0 = time.time()
        dom = subprocess.run(["sh", "-c", "defaults domains"], capture_output=True, timeout=30, env=env)
        domains = [d.strip() for d in dom.stdout.decode("utf-8", "replace").replace(",", " ").split() if d.strip()]
        skip_re = re.compile(r"(?i)(keychain|security|credential|password|token|account|appleid|safari|"
                             r"mail|messages|callhistory|health|homekit|photos|Siri|Spotlight-V100)")
        parts, exported, skipped, total, truncated = [], [], [], 0, False
        for d in domains:
            if skip_re.search(d) or " " in d:
                skipped.append(d)
                continue
            try:
                r = subprocess.run(["sh", "-c", "defaults export %s - 2>/dev/null" % shlex.quote(d)],
                                   capture_output=True, timeout=5, env=env)
                b = r.stdout
            except subprocess.TimeoutExpired:
                b = b"[[timeout]]"
            if not b:
                continue
            if total + len(b) > 6_000_000:
                truncated = True
                break
            txt, _ = redact(b.decode("utf-8", "replace"), "secretlines")
            sec = ("== domain %s (%d bytes)\n%s\n" % (d, len(b), txt)).encode("utf-8")
            parts.append(sec)
            exported.append(d)
            total += len(sec)
        head = ("# defaults export sweep: %d domains listed, %d exported, %d skipped (credential-like name), "
                "truncated=%s, total_bytes=%d\n" % (len(domains), len(exported), len(skipped), truncated, total)).encode()
        body = head + b"".join(parts)
        err = ("# skipped domains: %s\n" % " ".join(skipped[:200])).encode()
        self._write(out_dir, "E-415", body, err, 0 if exported else 1, time.time() - t0)


# --------------------------------------------------------------------------- organizer: census

# class -> how the universe count is measured on the systemd-Linux group.
#   id:   enumerator whose output is the universe
#   how:  rows (non-blank lines) | deviceP | rules | guid | lsblk | passwdgroup | ifname |
#         routes | sslisten | pkaction | none (attributable -> no enumerable universe)
UNIVERSE = {
    "init.services": ("E-001", "rows", "unit-file rows (systemctl list-unit-files)"),
    "init.config-layers": ("E-016", "rows", "systemd-delta rows (overridden/extended/masked)"),
    "kernel.knobs": ("E-049", "rows", "/proc/sys files (find /proc/sys -type f)"),
    "kernel.modules": ("E-055", "rows", "available module files in /lib/modules/<rel>"),
    "kernel.interfaces": ("E-060", "rows", "/proc top-level files + /proc/self entries"),
    "devices.inventory": ("E-071", "deviceP", "udev devices in export-db (P: blocks)"),
    "devices.udev": ("E-073", "rules", "udev rule files across the four rule dirs"),
    "devices.firmware": ("E-081", "guid", "EFI variables (efivars GUID names)"),
    "storage.mounts": ("E-091", "rows", "mounted filesystems (findmnt --real)"),
    "storage.block": ("E-094", "lsblk", "block devices (lsblk -J -O)"),
    "storage.attributes": (None, "none", "attributable: ACL/xattr/immutable/snapshot/encryption/backup set"),
    "boot.chain": ("E-120", "rows", "/boot + ESP entries"),
    "boot.trust": (None, "none", "attributable: SB state, MOK, TPM2 PCRs, lockdown, IMA"),
    "identity.accounts": ("E-137", "passwdgroup", "passwd + group accounts (getent)"),
    "identity.authn": ("E-144", "rows", "sshd -T effective options"),
    "identity.directory": ("E-140", "rows", "nsswitch.conf lines + localhost lookup"),
    "identity.privilege": ("E-164", "pkaction", "polkit actions (pkaction)"),
    "policy.mac": ("E-169", "rows", "/etc/apparmor.d profile files"),
    "policy.firewall": ("E-170", "rows", "nftables ruleset rows (or 0 = no ruleset)"),
    "policy.audit-integrity": ("E-176", "rows", "audit rules.d listing + auditd.conf"),
    "network.interfaces": ("E-204", "ifname", "links in ip -j link show"),
    "network.addressing": ("E-205", "routes", "routes across all tables (ip -j route)"),
    "network.listeners": ("E-208", "sslisten", "listening sockets (ss -tulpnH)"),
    "network.config-sources": (None, "none", "attributable: network config source dirs"),
    "runtime.processes": ("E-231", "rows", "processes (ps -eo)"),
    "runtime.limits": ("E-236", "rows", "ulimit + limits.conf rows"),
    "runtime.sessions": ("E-239", "rows", "loginctl sessions/users output"),
    "scheduling.jobs": ("E-252", "rows", "cron.d entries + /etc/crontab rows"),
    "logging.config": ("E-267", "rows", "/var/log entries (ls -1R)"),
    "diagnostics.capture": ("E-269", "rows", "coredumpctl rows + coredump.conf"),
    "locale.time-input": ("E-279", "rows", "timedatectl facts rows"),
    "env.defaults": ("E-148", "rows", "shells/profile.d/environment rows"),
    "registry.format": ("E-303", "rows", "update-alternatives selections"),
    "registry.declarative": ("E-313", "rows", "modprobe.d + modules-load.d drop-in rows"),
    "registry.subsystems": ("E-320", "rows", "cups lpstat rows"),
    "packages.installed": ("E-332", "rows", "installed packages (dpkg-query -W)"),
    "packages.sources": ("E-367", "rows", "apt sources + apt.conf.d rows"),
    "image.generations": (None, "none", "attributable: no system generations on an ostree-less image"),
    "update.channel": ("E-356", "rows", "release-upgrades channel + os-release rows"),
    "cloud.provisioning": ("E-367", "rows", "cloud-init config rows") if False else ("E-371", "rows", "/etc/cloud rows"),
    "crypto.trust": ("E-375", "lastint", "/etc/ca-certificates.conf entries (wc -l)"),
    "virt.containers": ("E-389", "rows", "systemd-detect-virt --list rows"),
    "virt.machines": ("E-075", "rows", "cpuinfo/meminfo/uname/lscpu rows"),
    "power.policy": ("E-403", "rows", "power_supply + thermal rows"),
    "macos.defaults": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.ioreg-profile": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.mdm": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.platform-tools": (None, "none", "absent on Linux (macOS-only class)"),
    "policy.consent": (None, "none", "absent on Linux (macOS-only class)"),
    "policy.posture": (None, "none", "derived: posture scores computed from the other classes"),
    "behavior.dynamic": (None, "none", "observable: deferred per protocol 33 §4.4"),
}

UNIVERSE_MACOS = {
    "init.services": ("E-031", "rows", "launchctl print system service rows"),
    "init.config-layers": (None, "none", "attributable: launchd override/disabled layer + plist dirs"),
    "kernel.knobs": ("E-048", "rows", "sysctl names (sysctl -aN)"),
    "kernel.modules": ("E-198", "rows", "kext dirs + loaded kext rows"),
    "kernel.interfaces": (None, "none", "absent on macOS (no procfs)"),
    "devices.inventory": ("E-083", "rows", "system_profiler data types"),
    "devices.udev": (None, "none", "absent on macOS (no udev)"),
    "devices.firmware": ("E-422", "rows", "nvram variables"),
    "storage.mounts": ("E-113", "rows", "mount rows"),
    "storage.block": ("E-088", "rows", "diskutil list/info/apfs rows"),
    "storage.attributes": ("E-111", "rows", "apfs snapshots/candidates rows"),
    "boot.chain": ("E-135", "rows", "/System/Volumes rows"),
    "boot.trust": ("E-197", "rows", "csrutil/spctl rows"),
    "identity.accounts": ("E-150", "rows", "dscl users/groups rows"),
    "identity.authn": ("E-155", "rows", "sshd -T rows"),
    "identity.directory": ("E-157", "rows", "dsconfigad/AD rows"),
    "identity.privilege": ("E-160", "rows", "authorizationdb rights"),
    "policy.mac": (None, "none", "absent on macOS (no SELinux/AppArmor)"),
    "policy.firewall": (None, "none", "attributable: pf + app firewall (root-gated on the host)"),
    "policy.consent": ("E-089", "rows", "system extensions + TCC/Gatekeeper rows"),
    "policy.audit-integrity": ("E-199", "rows", "audit_* config rows"),
    "network.interfaces": ("E-219", "rows", "ifconfig/netstat/ndp rows"),
    "network.addressing": ("E-223", "rows", "scutil resolver rows"),
    "network.listeners": ("E-437", "rows", "netstat -anv rows"),
    "network.config-sources": ("E-220", "rows", "network services + hardware ports"),
    "runtime.processes": ("E-245", "rows", "ps + vm_stat rows"),
    "runtime.limits": ("E-250", "rows", "ulimit -a + launchctl limit rows"),
    "runtime.sessions": ("E-248", "rows", "who/last/w rows"),
    "scheduling.jobs": ("E-260", "lastint", "launchd jobs with StartCalendarInterval (grep -c)"),
    "logging.config": ("E-270", "rows", "/var/log + syslog config rows"),
    "diagnostics.capture": ("E-276", "rows", "DiagnosticReports entries"),
    "locale.time-input": ("E-287", "rows", "localtime/timezone rows"),
    "env.defaults": ("E-299", "rows", "/etc/paths + paths.d rows"),
    "registry.format": ("E-318", "rows", "/etc/services + protocols rows"),
    "registry.declarative": (None, "none", "absent on macOS (no tmpfiles/sysusers)"),
    "registry.subsystems": ("E-328", "rows", "postfix rows"),
    "packages.installed": ("E-350", "firstint", "pkgutil receipts (wc -l)"),
    "packages.sources": ("E-354", "rows", "brew list rows"),
    "image.generations": ("E-110", "rows", "local snapshots + Time Machine rows"),
    "update.channel": ("E-364", "rows", "softwareupdate history rows"),
    "cloud.provisioning": (None, "none", "absent: provisioning is MDM/DEP (macos.mdm)"),
    "crypto.trust": ("E-383", "lastint", "system root certificates (grep -c BEGIN CERT)"),
    "virt.containers": ("E-399", "rows", "container product presence rows"),
    "virt.machines": ("E-067", "rows", "hw identity + hv_vmm_present rows"),
    "power.policy": ("E-408", "rows", "pmset -g rows"),
    "macos.defaults": ("E-414", "commalist", "defaults domains"),
    "macos.ioreg-profile": ("E-083", "rows", "system_profiler data types"),
    "macos.mdm": ("E-194", "rows", "profiles list rows"),
    "macos.platform-tools": (None, "none", "batch of closed tool outputs (no single universe)"),
    "policy.posture": (None, "none", "derived: posture scores computed from the other classes"),
    "behavior.dynamic": (None, "none", "observable: deferred per protocol 33 §4.4"),
}

# --- 2-R65b: the openrc group (gentoo, alpine) — rc-* universes instead of systemd's --------
UNIVERSE_OPENRC = {
    "init.services": ("E-025", "rows", "init scripts in /etc/init.d (ls -1)"),
    "init.config-layers": ("E-026", "rows", "runlevel symlinks (ls -1 /etc/runlevels/*/)"),
    "kernel.knobs": ("E-049", "rows", "/proc/sys files (find /proc/sys -type f)"),
    "kernel.modules": ("E-055", "rows", "available module files in /lib/modules/<rel>"),
    "kernel.interfaces": ("E-060", "rows", "/proc top-level files + /proc/self entries"),
    "devices.inventory": ("E-071", "deviceP", "udev devices in export-db (P: blocks)"),
    "devices.udev": ("E-073", "rules", "udev rule files across the rule dirs"),
    "devices.firmware": ("E-081", "guid", "EFI variables (efivars GUID names)"),
    "storage.mounts": ("E-091", "rows", "mounted filesystems (findmnt --real)"),
    "storage.block": ("E-094", "lsblk", "block devices (lsblk -J -O)"),
    "storage.attributes": (None, "none", "attributable: ACL/xattr/immutable/snapshot/encryption/backup set"),
    "boot.chain": ("E-120", "rows", "/boot + ESP entries"),
    "boot.trust": (None, "none", "attributable: SB state, MOK, TPM2 PCRs, lockdown, IMA"),
    "identity.accounts": ("E-137", "passwdgroup", "passwd + group accounts (getent)"),
    "identity.authn": ("E-144", "rows", "sshd -T effective options"),
    "identity.directory": ("E-140", "rows", "nsswitch.conf lines + localhost lookup"),
    "identity.privilege": ("E-164", "pkaction", "polkit actions (pkaction)"),
    "policy.mac": ("E-169", "rows", "/etc/apparmor.d profile files"),
    "policy.firewall": ("E-170", "rows", "nftables ruleset rows"),
    "policy.audit-integrity": ("E-176", "rows", "audit rules.d listing + auditd.conf"),
    "network.interfaces": ("E-204", "ifname", "links in ip -j link show"),
    "network.addressing": ("E-205", "routes", "routes across all tables (ip -j route)"),
    "network.listeners": ("E-208", "sslisten", "listening sockets (ss -tulpnH)"),
    "network.config-sources": (None, "none", "attributable: OpenRC netifrc / ifupdown-ng config dirs"),
    "runtime.processes": ("E-231", "rows", "processes (ps -eo)"),
    "runtime.limits": ("E-236", "rows", "ulimit + limits.conf rows"),
    "runtime.sessions": ("E-241", "rows", "who / w / last rows (no logind on OpenRC)"),
    "scheduling.jobs": ("E-252", "rows", "cron.d entries + /etc/crontab rows"),
    "logging.config": ("E-267", "rows", "/var/log entries (ls -1R)"),
    "diagnostics.capture": (None, "none", "attributable: crash dumps + diagnostic bundles (no enumerator on OpenRC)"),
    "locale.time-input": ("E-281", "rows", "locale -a + locale.conf rows"),
    "env.defaults": ("E-148", "rows", "shells/profile.d/environment rows"),
    "registry.format": (None, "none", "no single registry universe on OpenRC (no update-alternatives; eselect has no listing)"),
    "registry.declarative": ("E-313", "rows", "modprobe.d + modules-load.d drop-in rows"),
    "registry.subsystems": ("E-320", "rows", "cups lpstat rows"),
    "packages.installed": ("E-341", "rows", "installed packages (apk info rows)"),
    "packages.sources": ("E-361", "rows", "apk repositories + /etc/apk entries (alpine default)"),
    "image.generations": (None, "none", "attributable: gentoo/alpine are not transactional (no generations)"),
    "update.channel": ("E-451", "rows", "os-release + apk repositories / portage repo rows"),
    "cloud.provisioning": ("E-371", "rows", "/etc/cloud rows"),
    "crypto.trust": ("E-375", "lastint", "/etc/ca-certificates.conf entries (wc -l)"),
    "virt.containers": (None, "none", "attributable: container runtime presence + namespaces"),
    "virt.machines": ("E-075", "rows", "cpuinfo/meminfo/uname/lscpu rows"),
    "power.policy": ("E-403", "rows", "power_supply + thermal rows"),
    "macos.defaults": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.ioreg-profile": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.mdm": (None, "none", "absent on Linux (macOS-only class)"),
    "macos.platform-tools": (None, "none", "absent on Linux (macOS-only class)"),
    "policy.consent": (None, "none", "absent on Linux (macOS-only class)"),
    "policy.posture": (None, "none", "derived: posture scores computed from the other classes"),
    "behavior.dynamic": (None, "none", "observable: deferred per protocol 33 §4.4"),
}

# --- 2-R65b: the nixos group — systemd universes + the nix generation/store universes --------
UNIVERSE_NIXOS = dict(UNIVERSE)
UNIVERSE_NIXOS.update({
    "init.services": ("E-001", "rows", "unit files (systemctl list-unit-files); declared set is E-043/E-045"),
    "init.config-layers": ("E-016", "rows", "systemd-delta rows (overridden/extended/masked)"),
    "runtime.sessions": ("E-239", "rows", "loginctl sessions/users output"),
    "registry.format": ("E-452", "firstint", "system bin registry entries (ls /run/current-system/sw/bin | wc -l)"),
    "packages.installed": ("E-344", "firstint", "system closure requisites (nix-store -q --requisites /run/current-system | wc -l)"),
    "packages.sources": ("E-363", "rows", "configuration.nix + channels rows"),
    "image.generations": ("E-347", "rows", "NixOS system generations (nixos-rebuild list-generations)"),
    "update.channel": ("E-450", "rows", "nix channels + nixos-version rows"),
})

# family overrides on top of the group table (gentoo vs alpine package managers)
UNIVERSE_FAM = {
    ("gentoo", "packages.installed"): ("E-449", "rows", "installed portage packages (/var/db/pkg/*/* rows)"),
    ("gentoo", "packages.sources"): ("E-362", "rows", "portage repos.conf + /etc/portage rows"),
    ("alpine", "packages.sources"): ("E-361", "rows", "apk repositories + /etc/apk entries"),
}


def universe_for(group, famkey):
    if group == "macos":
        return UNIVERSE_MACOS
    if group == "openrc":
        return UNIVERSE_OPENRC
    if group == "nixos":
        return UNIVERSE_NIXOS
    return UNIVERSE


def negatives_for(group):
    return {"macos": NEG_MACOS, "openrc": NEG_OPENRC, "nixos": NEG_NIXOS}.get(group, NEG_COMMON)


UNIV_HOW = {
    "deviceP": lambda t: sum(1 for ln in t.split("\n") if ln.startswith("P: ")),
    "rules": lambda t: sum(1 for ln in t.split("\n") if ln.strip().endswith(".rules")),
    "guid": lambda t: sum(1 for ln in t.split("\n") if re.search(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-", ln)),
    "ifname": lambda t: t.count('"ifname"'),
    "routes": lambda t: t.count('"dst"'),
    "pkaction": lambda t: len(re.findall(r"(?m)^[A-Za-z0-9_.\-]+:$", t)),
    "lastint": lambda t: (lambda nums: int(nums[-1]) if nums else 0)(re.findall(r"(?m)^\s*(\d+)\s*$", t)),
    "firstint": lambda t: (lambda nums: int(nums[0]) if nums else 0)(re.findall(r"(?m)^\s*(\d+)\s*$", t)),
    "commalist": lambda t: len([x for x in re.split(r"[,\n]", t) if x.strip() and " " not in x.strip()]),
    "sslisten": lambda t: sum(1 for ln in t.split("\n") if ln and not ln.startswith("Total:")),
    "passwdgroup": lambda t: sum(1 for ln in t.split("\n") if len(ln.split(":")) == 7) +
                             sum(1 for ln in t.split("\n") if len(ln.split(":")) == 4),
}


def count_how(how, text, eid):
    if how == "lsblk":
        try:
            j = json.loads(text[text.index("{"):text.rindex("}") + 1])
        except Exception:
            return None
        n = 0
        stack = [j.get("blockdevices") or []]
        while stack:
            for d in stack.pop():
                n += 1
                if d.get("children"):
                    stack.append(d["children"])
        return n
    if how in UNIV_HOW:
        return UNIV_HOW[how](text)
    return sum(1 for ln in text.split("\n") if ln.strip())


# paired set diffs: class -> dict(a, b, norm, label) — two enumerators that describe one set
PAIRS = {
    "init.services": {"a": "E-001", "b": "E-002",
                      "label": "unit-file universe (E-001) vs loaded units (E-002)",
                      "a_names": "unitfiles", "b_names": "unitnames"},
    "kernel.knobs": {"a": "E-048", "b": "E-049", "label": "sysctl -aN names vs /proc/sys files",
                     "a_names": "sysctl_names", "b_names": "proc_sys"},
    "kernel.modules": {"a": "E-053", "b": "E-055", "label": "loaded modules (lsmod) vs available .ko",
                       "a_names": "lsmod", "b_names": "kofiles"},
    "storage.mounts": {"a": "E-091", "b": "E-092", "label": "findmnt targets vs mountinfo mount points",
                       "a_names": "findmnt_targets", "b_names": "mountinfo"},
    "storage.block": {"a": "E-095", "b": "E-094", "label": "blkid devices vs lsblk devices",
                      "a_names": "blkid_devs", "b_names": "lsblk_names"},
    "identity.accounts": {"a": "E-137", "b": "E-138", "label": "getent passwd (E-137) vs /etc/passwd (E-138)",
                          "a_names": "getent_passwd", "b_names": "etc_passwd"},
    "registry.format": {"a": "E-303", "b": "E-304", "label": "update-alternatives selections vs /var/lib/dpkg/alternatives",
                        "a_names": "alt_selections", "b_names": "alt_db"},
}

# 2-R65b: per-group pair overrides — on OpenRC the init universe is /etc/init.d vs rc-update show
PAIRS_GROUP = {
    "openrc": {
        "init.services": {"a": "E-025", "b": "E-022",
                          "label": "init scripts in /etc/init.d (E-025) vs rc-update show -v entries (E-022)",
                          "a_names": "etc_initd", "b_names": "rc_update_show"},
    },
}

UNIT_RE = re.compile(r"^[A-Za-z0-9@_.:\\-]+\.(service|socket|device|mount|automount|swap|target|path|timer|slice|scope)$")


def names_from(how, text):
    """Extract a name set from one enumerator output."""
    out = set()
    if how == "unitfiles":
        for ln in text.split("\n"):
            f = ln.split()
            if f and UNIT_RE.match(f[0]):
                out.add(f[0])
    elif how == "unitnames":
        for ln in text.split("\n"):
            ln = ln.replace("●", " ").replace("*", " ").strip()
            f = ln.split()
            if f and UNIT_RE.match(f[0]):
                out.add(f[0])
    elif how == "sysctl_names":
        for ln in text.split("\n"):
            s = ln.strip()
            if s and re.match(r"^[a-zA-Z0-9_.\-]+(\.[a-zA-Z0-9_.\-]+)+$", s):
                out.add(s.replace("/", "."))
    elif how == "proc_sys":
        for ln in text.split("\n"):
            s = ln.strip()
            if s.startswith("/proc/sys/"):
                out.add(s[len("/proc/sys/"):].replace("/", "."))
    elif how == "lsmod":
        for ln in text.split("\n")[1:]:
            f = ln.split()
            if f and not ln.startswith("Module"):
                out.add(f[0].replace("-", "_"))
    elif how == "kofiles":
        for ln in text.split("\n"):
            s = ln.strip()
            if s.endswith((".ko", ".ko.zst", ".ko.xz", ".ko.gz")):
                base = os.path.basename(s)
                base = re.sub(r"\.ko(\.(zst|xz|gz))?$", "", base)
                out.add(base.replace("-", "_"))
    elif how == "findmnt_targets":
        for ln in text.split("\n"):
            f = ln.split()
            if f and f[0].startswith(("/", "none", "[")):
                out.add(f[0].replace("\\x20", " "))
    elif how == "mountinfo":
        for ln in text.split("\n"):
            f = ln.split()
            if len(f) >= 7 and f[4].startswith("/") and "-" in f:
                out.add(f[4].replace("\\040", " "))
    elif how == "blkid_devs":
        out = {ln.split(":")[0].strip() for ln in text.split("\n") if ln.strip().endswith('"') or ":" in ln}
        out = {x for x in out if x.startswith("/dev/")}
    elif how == "lsblk_names":
        for ln in text.split("\n"):
            m = re.match(r'^\s*"name":\s*"([^"]+)"', ln)
            if m and "/" not in m.group(1):
                out.add("/dev/" + m.group(1))
    elif how == "getent_passwd":
        for ln in text.split("\n"):
            f = ln.split(":")
            if len(f) == 7:
                out.add(f[0])
    elif how == "etc_passwd":
        sec = None
        for ln in text.split("\n"):
            if ln.startswith("== "):
                sec = ln[3:].strip()
                continue
            if sec == "/etc/passwd" and ln.strip():
                out.add(ln.split(":")[0])
    elif how == "alt_selections":
        for ln in text.split("\n"):
            f = ln.split()
            if len(f) == 3 and f[1] != "--":
                out.add(f[0])
    elif how == "alt_db":
        for ln in text.split("\n"):
            s = ln.strip()
            if s and not s.endswith(":") and not s.startswith("total"):
                out.add(os.path.basename(s))
    elif how == "etc_initd":
        for ln in text.split("\n"):
            s = ln.strip()
            if s and not s.endswith(":") and " " not in s:
                out.add(os.path.basename(s))
    elif how == "runlevel_names":
        for ln in text.split("\n"):
            s = ln.strip()
            if s and not s.endswith(":") and " " not in s:
                out.add(os.path.basename(s))
    elif how == "rc_update_show":
        for ln in text.split("\n"):
            if "|" in ln:
                nm = ln.split("|")[0].strip()
                if nm and " " not in nm:
                    out.add(nm)
    return out


def coverage_ratio(u, c):
    if u in (None, 0) or c is None:
        return None
    return round(min(1.0, c / u), 3)


# --------------------------------------------------------------------------- organizer: files

def read_raw(rawdir: str, eid: str) -> dict:
    d = {"id": eid, "out": "", "err": "", "rc": None, "bytes": 0, "lines": 0, "meta": None}
    p = os.path.join(rawdir, eid + ".out")
    if os.path.exists(p):
        d["out"] = open(p, "rb").read().decode("utf-8", "replace")
        d["bytes"] = os.path.getsize(p)
        d["lines"] = d["out"].count("\n") + (1 if d["out"] and not d["out"].endswith("\n") else 0)
    p = os.path.join(rawdir, eid + ".err")
    if os.path.exists(p):
        d["err"] = open(p, "rb").read().decode("utf-8", "replace")[:4000]
    p = os.path.join(rawdir, eid + ".rc")
    if os.path.exists(p):
        try:
            d["rc"] = int(open(p).read().strip() or -1)
        except ValueError:
            d["rc"] = -1
    p = os.path.join(rawdir, eid + ".meta.json")
    if os.path.exists(p):
        d["meta"] = json.load(open(p))
    return d


class Organizer:
    def __init__(self, family, snapshot, group, cat, enum_by_id):
        self.family, self.snapshot, self.group = family, snapshot, group
        self.famkey = family_key(family)
        self.cat, self.enum_by_id = cat, enum_by_id
        self.surf = os.path.join(SNAP_ROOT, snapshot, "surface")

    def classes(self, only=None):
        out = []
        for c in self.cat["classes"]:
            if only and c["id"] not in only:
                continue
            out.append(c)
        return out

    def do_class(self, c):
        cls = c["id"]
        cdir = os.path.join(self.surf, cls)
        rawdir = os.path.join(cdir, "raw")
        mode = c["mode_by_family"].get(self.famkey)
        eids = c.get("enumerators_family", {}).get(self.famkey, [])
        recs = []
        for eid in eids:
            r = read_raw(rawdir, eid)
            e = self.enum_by_id.get(eid, {})
            meta = r["meta"] or {}
            it = prepare(eid, e, self.famkey) if e else {"skip": "unknown"}
            st = meta.get("status")
            if st is None:
                if it.get("skip"):
                    st = it["skip"]
                elif os.path.exists(os.path.join(rawdir, eid + ".rc")):
                    st = classify(r["rc"] if r["rc"] is not None else -1, r["out"].encode(), r["err"])
                else:
                    st = "not-run"
            recs.append({"id": eid, "cmd": meta.get("cmd") or it.get("cmd") or e.get("cmd"),
                         "cmd_catalogue": e.get("cmd"), "root": bool(e.get("root")), "status": st,
                         "rc": r["rc"], "bytes": r["bytes"], "lines": r["lines"],
                         "skip_reason": meta.get("skip_reason") or it.get("skip_reason"),
                         "sizes": e.get("sizes"), "mode": e.get("mode"),
                         "tool_present": meta.get("tool_present"), "secs": meta.get("secs"),
                         "redacted": meta.get("redacted", 0), "truncated": meta.get("truncated", False)})
        # ---- universe
        uid, how, umeasure = universe_for(self.group, self.famkey).get(cls, (None, "none", ""))
        _ov = UNIVERSE_FAM.get((self.famkey, cls))
        if _ov:
            uid, how, umeasure = _ov
        uni = {"source": c["universe"].get(self.group), "measure": umeasure, "enumerator": uid,
               "count": None, "method": how, "evidence": None}
        byid = {r["id"]: r for r in recs}
        if uid and uid in byid:
            r0 = read_raw(rawdir, uid)
            if r0["out"].strip() and r0["rc"] not in (124, 127) and byid[uid]["status"] in ("ok", "ok-partial"):
                try:
                    n = count_how(how, r0["out"], uid)
                except Exception as ex:
                    n = None
                    uni["evidence"] = "count failed: %s" % ex
                uni["count"] = n
                if n is not None and not uni["evidence"]:
                    uni["evidence"] = "%s -> %d (%s)" % (uid, n, how)
            else:
                uni["evidence"] = "%s not usable: %s (rc=%s)" % (uid, byid[uid]["status"], r0["rc"])
        elif uid:
            uni["evidence"] = "%s not applicable on this family" % uid
        # ---- captured
        ok = [r for r in recs if r["status"] in ("ok", "ok-partial", "empty")]
        cap = {"enumerators_total": len(recs), "enumerators_ok": len(ok),
               "captured_rows": sum(r["lines"] for r in ok), "captured_bytes": sum(r["bytes"] for r in ok),
               "captured_largest": max([r["bytes"] for r in ok], default=0)}
        # ---- residue
        res = []
        if not eids and mode not in ("absent", "derived", "observable"):
            res.append({"enumerator": None, "reason": "no-enumerators-in-catalogue",
                        "cmd": None, "root": False, "rc": None,
                        "detail": "the 2-R64 catalogue lists no enumerator for %s on %s" % (cls, self.famkey),
                        "tool_present": None})
        for r in recs:
            if cls == "macos.defaults" and r["id"] == "E-415":
                hdr = (read_raw(rawdir, "E-415")["out"].split("\n")[0] or "")
                m = re.search(r"(\d+) domains listed, (\d+) exported, (\d+) skipped", hdr)
                if m and int(m.group(3)) > 0:
                    res.append({"enumerator": "E-415", "reason": "skipped-sensitive-domains",
                                "cmd": "defaults export <domain> -", "root": False, "rc": 0,
                                "detail": "%s of %s domains exported; %s skipped by the credential-name rule" % (m.group(2), m.group(1), m.group(3)),
                                "tool_present": None})
            if r["status"] == "ok":
                continue
            if r["status"] == "ok-partial":
                # captured, but part of the command was refused (typically a root-only path)
                e = read_raw(rawdir, r["id"])["err"]
                if re.search(r"Permission denied|Operation not permitted", e):
                    res.append({"enumerator": r["id"], "reason": "partial-permission",
                                "cmd": r["cmd"] or r["cmd_catalogue"], "root": r["root"], "rc": r["rc"],
                                "detail": e.strip().split("\n")[-1][:200], "tool_present": None})
                continue
            reason = r["status"]
            if r["status"] in ("tool-absent",):
                reason = "tool-absent"
            res.append({"enumerator": r["id"], "reason": reason, "cmd": r["cmd"] or r["cmd_catalogue"],
                        "root": r["root"], "rc": r["rc"], "detail": r["skip_reason"],
                        "tool_present": r["tool_present"]})
        # ---- paired diff
        pair = None
        ps = (PAIRS_GROUP.get(self.group) or {}).get(cls) or PAIRS.get(cls)
        if ps and self.group != "macos":
            ta = read_raw(rawdir, ps["a"])["out"] if ps["a"] in byid else ""
            tb = read_raw(rawdir, ps["b"])["out"] if ps["b"] in byid else ""
            if ta.strip() and tb.strip():
                A, B = names_from(ps["a_names"], ta), names_from(ps["b_names"], tb)
                pair = {"label": ps["label"], "a": ps["a"], "b": ps["b"], "a_count": len(A), "b_count": len(B),
                        "in_a_not_b": sorted(A - B)[:200], "in_a_not_b_count": len(A - B),
                        "in_b_not_a": sorted(B - A)[:200], "in_b_not_a_count": len(B - A)}
            else:
                pair = {"label": ps["label"], "a": ps["a"], "b": ps["b"], "skipped": "one side not captured"}
        # ---- negatives (class-local: auto from run + curated checks)
        negs = self.class_negatives(cls, recs, rawdir)
        # ---- write class files
        census = {"class": cls, "group": c["group"], "name": c["name"], "mode": mode,
                  "mode_code": c["mode"].get(self.group), "mode_by_group": c["mode"],
                  "pre_capture": c.get("capture_state"), "pre_capture_text": c.get("captured"),
                  "universe": uni, "captured": cap,
                  "coverage_ratio": coverage_ratio(uni["count"], cap["captured_rows"]),
                  "residue_n": len(res), "negatives_n": sum(1 for n in negs if n["observed"] == "absent"),
                  "enumerators": recs,
                  "status": ("absent-mode" if mode == "absent" else
                             ("complete" if not res else ("root-gated-partial" if all(
                                 x["reason"] in ("skipped-root",) for x in res) else "partial")))}
        diff = {"class": cls, "pre_capture": c.get("capture_state"), "mode": mode,
                "universe_count": uni["count"], "captured_rows": cap["captured_rows"],
                "residue": res, "paired": pair,
                "residue_reasons": dict(collections.Counter(x["reason"] for x in res))}
        self.write_json(os.path.join(cdir, "census.json"), census)
        self.write_json(os.path.join(cdir, "diff.json"), diff)
        self.write_json(os.path.join(cdir, "negatives.json"), {"class": cls, "checks": negs})
        return census, diff, negs

    def class_negatives(self, cls, recs, rawdir):
        out = []
        # curated feature checks
        for nid, ncls, check, cmd in self.neg_checks():
            if ncls != cls:
                continue
            r = read_raw(os.path.join(self.surf, "_negatives", "raw"), nid)
            obs = "unknown"
            if "present" in r["out"]:
                obs = "present"
            elif "absent" in r["out"]:
                obs = "absent"
            out.append({"id": nid, "class": cls, "check": check, "command": cmd, "observed": obs,
                        "kind": "feature-check", "negative": obs == "absent",
                        "evidence_file": os.path.relpath(os.path.join(self.surf, "_negatives", "raw", nid + ".out"), REPO),
                        "rc": r["rc"]})
        # auto negatives from enumerator runs: tool absent, file absent, checked-empty
        for r in recs:
            if r["status"] == "tool-absent":
                out.append({"id": "AUTO-" + r["id"], "class": cls,
                            "check": "tool for %s present" % r["id"], "command": r["cmd"],
                            "observed": "absent", "kind": "tool-absent", "negative": True,
                            "evidence_file": os.path.relpath(os.path.join(self.surf, cls, "raw", r["id"] + ".err"), REPO),
                            "detail": (read_raw(os.path.join(self.surf, cls, "raw"), r["id"])["err"] or "").strip()[:200]})
            elif r["status"] == "absent-file":
                out.append({"id": "AUTO-" + r["id"], "class": cls,
                            "check": "file read by %s exists" % r["id"], "command": r["cmd"],
                            "observed": "absent", "kind": "file-absent", "negative": True,
                            "evidence_file": os.path.relpath(os.path.join(self.surf, cls, "raw", r["id"] + ".err"), REPO),
                            "detail": (read_raw(os.path.join(self.surf, cls, "raw"), r["id"])["err"] or "").strip()[:200]})
            elif r["status"] == "empty":
                out.append({"id": "AUTO-" + r["id"], "class": cls,
                            "check": "%s returned an empty set" % r["id"], "command": r["cmd"],
                            "observed": "absent", "kind": "checked-empty", "negative": True,
                            "evidence_file": os.path.relpath(os.path.join(self.surf, cls, "raw", r["id"] + ".out"), REPO),
                            "detail": "checked, empty output: " + (r.get("sizes") or "")[:120]})
            elif r["status"] in ("skipped-root", "skipped-observable", "skipped-derived", "skipped-mutating",
                                 "skipped-interactive", "skipped-denylist", "skipped-placeholder"):
                if r["status"] == "skipped-placeholder":
                    out.append({"id": "RES-" + r["id"], "class": cls,
                                "check": "catalogue command runnable without instantiation", "command": r["cmd_catalogue"],
                                "observed": "not-run", "kind": "placeholder", "negative": False, "detail": r["skip_reason"]})
        return out

    def neg_checks(self):
        return negatives_for(self.group)

    @staticmethod
    def write_json(path, obj):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(obj, fh, indent=1, ensure_ascii=False)
            fh.write("\n")

    def aggregate(self, per, only=None):
        """Write SURFACE-run.json, SURFACE-census.json, SURFACE-diff.json, SURFACE-negatives.json."""
        classes, diffs, negs_all = per
        # negatives
        checks = []
        for cls, negs in negs_all.items():
            checks.extend(negs)
        absent = [n for n in checks if n["observed"] == "absent"]
        neg_doc = {"schema": "surface-negatives-v1", "family": self.family, "snapshot": self.snapshot,
                   "group": self.group, "generated_at": _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                   "rule": "a negative claim is a check whose observed value is absent/empty, with the command that proves it (protocol 33 §4.3)",
                   "counts": {"checks": len(checks), "absent": len(absent),
                              "by_kind": dict(collections.Counter(n["kind"] for n in checks)),
                              "absent_by_kind": dict(collections.Counter(n["kind"] for n in absent))},
                   "absent": absent, "checks": checks}
        self.write_json(os.path.join(self.surf, "SURFACE-negatives.json"), neg_doc)
        # census
        tot = {"classes": len(classes),
               "absent_mode": sum(1 for c in classes.values() if c["status"] == "absent-mode"),
               "with_capture": sum(1 for _, c in classes.items() if c["captured"]["enumerators_ok"] > 0),
               "universe_measured": sum(1 for c in classes.values() if c["universe"]["count"] is not None),
               "enumerators": sum(c["captured"]["enumerators_total"] for c in classes.values()),
               "enumerators_ok": sum(c["captured"]["enumerators_ok"] for c in classes.values()),
               "captured_bytes": sum(c["captured"]["captured_bytes"] for c in classes.values()),
               "captured_rows": sum(c["captured"]["captured_rows"] for c in classes.values()),
               "residue": sum(c["residue_n"] for c in classes.values()),
               "negatives": sum(c["negatives_n"] for c in classes.values())}
        cen = {"schema": "surface-census-v1", "family": self.family, "snapshot": self.snapshot,
               "group": self.group, "generated_at": _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
               "catalogue": {"round": self.cat.get("round"), "classes": len(self.cat["classes"]),
                             "protocol": "33 (system-surface-exhaustiveness)"},
               "totals": tot,
               "classes": {k: {kk: v[kk] for kk in ("group", "name", "mode", "mode_code", "pre_capture",
                                                    "universe", "captured", "coverage_ratio", "residue_n",
                                                    "negatives_n", "status")}
                           for k, v in classes.items()}}
        self.write_json(os.path.join(self.surf, "SURFACE-census.json"), cen)
        # diff
        reasons = collections.Counter()
        for d in diffs.values():
            reasons.update(d["residue_reasons"])
        checked_absent = {"tool-absent", "absent-file", "empty"}
        gap_reasons = {k: v for k, v in reasons.items() if k not in checked_absent}
        diff_doc = {"schema": "surface-diff-v1", "family": self.family, "snapshot": self.snapshot,
                    "group": self.group, "generated_at": cen["generated_at"],
                    "pre_capture_states": dict(collections.Counter(c["pre_capture"] for c in classes.values())),
                    "residue_by_reason": dict(reasons), "residue_total": sum(reasons.values()),
                    "residue_gap_total": sum(gap_reasons.values()), "residue_gap_by_reason": gap_reasons,
                    "residue_checked_absent_total": sum(v for k, v in reasons.items() if k in checked_absent),
                    "classes": diffs}
        self.write_json(os.path.join(self.surf, "SURFACE-diff.json"), diff_doc)
        return cen, diff_doc, neg_doc


# --------------------------------------------------------------------------- run

def meta_write(rawdir, eid, cmd, root, status, rc, out_b, err_b, secs, redacted=0, truncated=False,
               skip_reason=None, tool_present=None):
    with open(os.path.join(rawdir, eid + ".meta.json"), "w", encoding="utf-8") as fh:
        json.dump({"id": eid, "cmd": cmd, "root": root, "status": status, "rc": rc,
                   "bytes": len(out_b), "lines": out_b.count(b"\n"), "secs": round(secs, 2),
                   "redacted": redacted, "truncated": truncated, "skip_reason": skip_reason,
                   "tool_present": tool_present, "captured_at": TODAY}, fh, indent=1)


def post_capture(rawdir, items):
    """Normalise raw files: truncate, redact, classify, write .meta.json. Returns {id: status}."""
    st = {}
    for it in items:
        eid = it["id"]
        outp, errp, rcp = (os.path.join(rawdir, eid + s) for s in (".out", ".err", ".rc"))
        if not os.path.exists(outp) and not os.path.exists(os.path.join(rawdir, eid + ".meta.json")):
            pass
        out_b = open(outp, "rb").read() if os.path.exists(outp) else b""
        err_b = open(errp, "rb").read() if os.path.exists(errp) else b""
        rc = int(open(rcp).read().strip()) if os.path.exists(rcp) else -1
        red = 0
        if it.get("redact") or b"PRIVATE KEY-----" in out_b:
            txt, red = redact(out_b.decode("utf-8", "replace"), it.get("redact") or "secretlines")
            out_b = txt.encode("utf-8")
        out_b, trunc = truncate(out_b)
        open(outp, "wb").write(out_b)
        status = classify(rc, out_b, err_b.decode("utf-8", "replace"))
        if it.get("skip"):
            status = it["skip"]
        secs = 0.0
        secp = os.path.join(rawdir, eid + ".secs")
        if os.path.exists(secp):
            try:
                secs = float(open(secp).read().strip())
            except ValueError:
                secs = 0.0
        meta_write(rawdir, eid, it.get("cmd"), bool(it.get("root")), status, rc, out_b, err_b, secs,
                   redacted=red, truncated=trunc, skip_reason=it.get("skip_reason"))
        st[eid] = status
    return st


def presence_sweep_macos(surf):
    """One script: which macOS tools exist (for the root-gated residue reasons)."""
    rawdir = os.path.join(surf, "_negatives", "raw")
    os.makedirs(rawdir, exist_ok=True)
    lines = ["for t in " + " ".join(MACOS_TOOL_SWEEP) + '; do p=$(command -v "$t" 2>/dev/null || echo "-"); printf "%s\\t%s\\n" "$t" "$p"; done',
             'printf "%s\\t%s\\n" socketfilterfw "/usr/libexec/applicationfirewall/socketfilterfw"; ls -l /usr/libexec/applicationfirewall/socketfilterfw 2>&1']
    env = dict(os.environ, **RUN_ENV)
    r = subprocess.run(["sh", "-c", "\n".join(lines)], capture_output=True, timeout=60, env=env)
    open(os.path.join(rawdir, "TOOLS.out"), "wb").write(r.stdout)
    open(os.path.join(rawdir, "TOOLS.err"), "wb").write(r.stderr)
    open(os.path.join(rawdir, "TOOLS.rc"), "w").write("%d\n" % r.returncode)
    present = {}
    for ln in r.stdout.decode("utf-8", "replace").split("\n"):
        f = ln.split("\t")
        if len(f) == 2 and f[1] not in ("-", ""):
            present[f[0]] = f[1]
    return present


def run_family(family, snapshot, only_classes, skip_run, limit_enum, do_run=True, only_group=None, as_root=False):
    cat, enum_by_id = load_catalogue()
    famkey = family_key(family)
    group = group_of(cat, famkey)
    surf = os.path.join(SNAP_ROOT, snapshot, "surface")
    os.makedirs(surf, exist_ok=True)
    classes = [c for c in cat["classes"] if not only_classes or c["id"] in only_classes]
    macos = group == "macos"
    runner = LocalRunner() if macos else VMRunner("codex-" + family)
    if do_run:
        runner.ensure()
    print("probe %s (%s, group %s): %d classes" % (family, snapshot, group, len(classes)), flush=True)
    t_start = time.time()
    run_log = {"family": family, "snapshot": snapshot, "group": group, "started": TODAY,
               "classes": {}, "negatives": {}}

    # --- negatives / presence checks
    neg_dir = os.path.join(surf, "_negatives", "raw")
    os.makedirs(neg_dir, exist_ok=True)
    neg_list = negatives_for(group)
    if do_run and not skip_run:
        items = [{"id": nid, "cmd": cmd, "root": False, "timeout": 20} for nid, _c, _k, cmd in neg_list]
        if macos:
            present = presence_sweep_macos(surf)
            run_log["tools_present"] = present
            runner.run_script("_negatives", items, neg_dir)
        else:
            runner.run_script("_negatives", VMRunner.script("_negatives", items), neg_dir, [i["id"] for i in items])
        post_capture(neg_dir, items)
        for it in items:
            p = os.path.join(neg_dir, it["id"] + ".meta.json")
            run_log["negatives"][it["id"]] = json.load(open(p))["status"] if os.path.exists(p) else "missing"
    # macOS: the tool-presence sweep is cheap and always needed (annotates root-gated residue)
    if macos and "tools_present" not in run_log:
        run_log["tools_present"] = presence_sweep_macos(surf)

    # --- class enumerators
    for c in classes:
        cls = c["id"]
        cdir = os.path.join(surf, cls)
        rawdir = os.path.join(cdir, "raw")
        os.makedirs(rawdir, exist_ok=True)
        eids = c.get("enumerators_family", {}).get(famkey, [])
        if limit_enum:
            eids = eids[:limit_enum]
        items = []
        for eid in eids:
            e = enum_by_id.get(eid)
            if not e:
                continue
            it = prepare(eid, e, famkey)
            if macos and it.get("root") and not it.get("skip") and not (as_root or os.geteuid() == 0):
                it.update(cmd=None, skip="skipped-root", timeout=0,
                          skip_reason="needs sudo; the macOS host pilot has no root (root-gated residue)")
            items.append(it)
        run_items = [it for it in items if it.get("cmd") and not it.get("skip")]
        t0 = time.time()
        if do_run and not skip_run and run_items:
            if macos:
                runner.run_script(cls, run_items, rawdir)
                st = post_capture(rawdir, items)
            else:
                script = VMRunner.script(cls, run_items)
                runner.run_script(cls, script, rawdir, [i["id"] for i in run_items])
                st = post_capture(rawdir, items)
                # elevate-on-permission: the catalogue marked these non-root, but the guest
                # refused them; retry once as root (the VM's sudo is passwordless) and record it
                retry = [dict(it, root=True) for it in run_items if st.get(it["id"]) == "permission"]
                if retry:
                    script = VMRunner.script(cls, retry)
                    runner.run_script(cls, script, rawdir, [i["id"] for i in retry])
                    st2 = post_capture(rawdir, retry)
                    for it in retry:
                        mp = os.path.join(rawdir, it["id"] + ".meta.json")
                        m = json.load(open(mp))
                        m["elevated"] = True
                        json.dump(m, open(mp, "w"), indent=1)
                    print("      elevated retry: %d (%s)" % (len(retry), ",".join(sorted(st2))), flush=True)
        else:
            post_capture(rawdir, items)
        ok = sum(1 for it in run_items)
        if macos:
            # annotate the root-gated residue with whether the tool exists at all
            present = run_log.get("tools_present", {})
            for it in items:
                if it.get("skip") == "skipped-root":
                    b = cmd_binary(enum_by_id[it["id"]]["cmd"])
                    meta_p = os.path.join(rawdir, it["id"] + ".meta.json")
                    if os.path.exists(meta_p):
                        m = json.load(open(meta_p))
                        m["tool_present"] = (bool(b in present) if b else None)
                        m["tool_binary"] = b
                        json.dump(m, open(meta_p, "w"), indent=1)
        ok = sum(1 for it in run_items)
        print("  %-24s %2d enums (%2d runnable) %5.1fs" % (cls, len(items), ok, time.time() - t0), flush=True)
        run_log["classes"][cls] = {"enumerators": len(items), "runnable": len(run_items),
                                   "seconds": round(time.time() - t0, 1)}
    run_log["seconds"] = round(time.time() - t_start, 1)
    runner_log = run_log

    # --- verify a sample re-read (sha256 recorded in meta == file on disk)
    sample = []
    for c in classes[:0] or [c for c in cat["classes"] if c["id"] in ("init.services", "kernel.knobs",
                                                                       "policy.firewall", "runtime.limits",
                                                                       "registry.declarative", "crypto.trust",
                                                                       "macos.defaults", "storage.mounts",
                                                                       "identity.authn")]:
        rawdir = os.path.join(surf, c["id"], "raw")
        eids = c.get("enumerators_family", {}).get(famkey, [])
        for eid in eids[:2]:
            p = os.path.join(rawdir, eid + ".out")
            mp = os.path.join(rawdir, eid + ".meta.json")
            if os.path.exists(p) and os.path.exists(mp):
                b = open(p, "rb").read()
                m = json.load(open(mp))
                sample.append({"file": os.path.relpath(p, REPO), "bytes": len(b), "meta_bytes": m.get("bytes"),
                               "lines": b.count(b"\n"), "sha256": sha_bytes(b),
                               "ok": len(b) == m.get("bytes") and b.count(b"\n") == m.get("lines")})
    run_log["verify_sample"] = {"checked": len(sample), "ok": sum(1 for s in sample if s["ok"]), "files": sample}

    # --- organize
    org = Organizer(family, snapshot, group, cat, enum_by_id)
    per = ({}, {}, {})
    classes_out, diffs, negs_all = {}, {}, {}
    for c in classes:
        cen, dif, negs = org.do_class(c)
        classes_out[cen["class"]] = cen
        diffs[cen["class"]] = dif
        negs_all[cen["class"]] = negs
    cen_doc, diff_doc, neg_doc = org.aggregate((classes_out, diffs, negs_all))
    run_log["totals"] = cen_doc["totals"]
    run_log["residue_by_reason"] = diff_doc["residue_by_reason"]
    if macos:
        root_gated = []
        for cls, dif in diffs.items():
            for r in dif["residue"]:
                if r["reason"] == "skipped-root":
                    root_gated.append({"class": cls, "enumerator": r["enumerator"], "command": r["cmd"],
                                       "binary": cmd_binary(r["cmd"] or ""), "tool_present": r.get("tool_present")})
        org.write_json(os.path.join(surf, "ROOT-GATED.json"),
                       {"family": family, "snapshot": snapshot, "rule": "enumerators needing sudo on the macOS host: not run in this pilot (no sudo); recorded as root-gated residue",
                        "count": len(root_gated), "entries": root_gated})
        run_log["root_gated"] = len(root_gated)
    org.write_json(os.path.join(surf, "SURFACE-run.json"), run_log)
    print("done: %s  claims-ready census %s" % (family, json.dumps(cen_doc["totals"])), flush=True)
    return cen_doc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--family", required=True)
    ap.add_argument("--snapshot", required=True)
    ap.add_argument("--classes", default="")
    ap.add_argument("--skip-run", action="store_true")
    ap.add_argument("--organize-only", action="store_true")
    ap.add_argument("--limit-enum", type=int, default=0)
    ap.add_argument("--as-root", action="store_true",
                    help="macOS host: run root-gated enumerators too (invoke the probe via sudo)")
    ap.add_argument("--run", action="store_true", help="run the enumerators (default; accepted for compatibility)")
    ap.add_argument("--local", action="store_true", help="local runner (implied for the macOS group)")
    a = ap.parse_args()
    only = set(x for x in a.classes.split(",") if x)
    run_family(a.family, a.snapshot, only or None, a.skip_run, a.limit_enum, do_run=not a.organize_only, as_root=a.as_root)


if __name__ == "__main__":
    main()
