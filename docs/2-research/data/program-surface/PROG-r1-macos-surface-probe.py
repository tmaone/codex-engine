#!/usr/bin/env python3
"""R-PROG-1 host probe: macOS 27.3.1 (arm64) program-surface shape.

Read-only. Counts executables (regular file or symlink-to-regular, mode & 0o111,
basename), classifies by container magic (Mach-O 64, fat/universal, script
shebang, other), counts symlinks/hardlinks, and lists system-only locations.
Writes JSON to stdout and to PROG-r1-macos-surface-probe.json next to this file.
"""
import json
import os
import stat
import subprocess
import collections

DIRS = ["/bin", "/usr/bin", "/sbin", "/usr/sbin", "/usr/libexec",
        "/System/Cryptexes/App/usr/bin", "/System/Cryptexes/App/usr/sbin",
        "/System/Cryptexes/OS/usr/bin", "/opt/homebrew/bin", "/opt/homebrew/sbin",
        "/usr/local/bin", "/usr/local/sbin"]


def kind(path):
    try:
        with open(path, "rb") as f:
            head = f.read(4)
    except OSError:
        return "unreadable"
    if head[:2] == b"#!":
        return "script"
    if head == b"\xca\xfe\xba\xbe" or head == b"\xbe\xba\xfe\xca":
        return "fat-or-class"
    if head in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe"):
        return "macho"
    if head[:2] == b"PK":
        return "zip"
    return "other"


def scan(d):
    out = collections.Counter()
    names = []
    if not os.path.isdir(d):
        return None
    for e in sorted(os.listdir(d)):
        p = os.path.join(d, e)
        try:
            st = os.lstat(p)
        except OSError:
            continue
        if stat.S_ISLNK(st.st_mode):
            try:
                t = os.stat(p)
            except OSError:
                out["broken_symlink"] += 1
                continue
            if not stat.S_ISREG(t.st_mode):
                out["symlink_nonfile"] += 1
                continue
            out["symlink"] += 1
            out["exec_" + kind(p)] += 1
            names.append(e)
            continue
        if stat.S_ISREG(st.st_mode):
            if st.st_mode & 0o111:
                out["exec"] += 1
                out["exec_" + kind(p)] += 1
                if st.st_nlink > 1:
                    out["hardlinked"] += 1
                names.append(e)
            else:
                out["non_exec_file"] += 1
        elif stat.S_ISDIR(st.st_mode):
            out["dir"] += 1
    return {"counts": dict(out), "names": names}


def sh(cmd):
    try:
        r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=60)
        return r.stdout.strip()
    except Exception as e:  # noqa
        return f"ERR {e}"


res = {"host": {
    "sw_vers": sh("sw_vers"),
    "uname": sh("uname -a"),
    "loadavg": os.getloadavg(),
    "mounted_root": sh("mount | grep ' on / ' "),
    "csrutil": sh("csrutil status 2>&1 || true"),
}}

dirs = {}
allnames = {}
for d in DIRS:
    r = scan(d)
    if r is None:
        dirs[d] = {"exists": False}
        continue
    dirs[d] = {"exists": True, "counts": r["counts"], "n_names": len(r["names"])}
    allnames[d] = set(r["names"])
res["dirs"] = dirs
res["unique_basenames_std4"] = len(allnames.get("/bin", set()) | allnames.get("/usr/bin", set())
                                | allnames.get("/sbin", set()) | allnames.get("/usr/sbin", set()))
std4 = (allnames.get("/bin", set()) | allnames.get("/usr/bin", set())
        | allnames.get("/sbin", set()) | allnames.get("/usr/sbin", set()))
res["unique_basenames_std5_with_libexec"] = len(std4 | allnames.get("/usr/libexec", set()))
res["overlap_homebrew_std4"] = len(allnames.get("/opt/homebrew/bin", set())
                                   & (allnames.get("/bin", set()) | allnames.get("/usr/bin", set())
                                      | allnames.get("/sbin", set()) | allnames.get("/usr/sbin", set())))
res["unique_homebrew_plus_std4"] = len(allnames.get("/opt/homebrew/bin", set())
                                       | allnames.get("/bin", set()) | allnames.get("/usr/bin", set())
                                       | allnames.get("/sbin", set()) | allnames.get("/usr/sbin", set()))

# --- system-only / sealed locations
res["cryptex_and_system"] = {
    "cryptex_dir_listing": sh("ls -d /System/Cryptexes/* 2>/dev/null"),
    "cryptex_app_usr_bin_count": sh("ls /System/Cryptexes/App/usr/bin 2>/dev/null | wc -l"),
    "cryptex_app_usr_sbin_count": sh("ls /System/Cryptexes/App/usr/sbin 2>/dev/null | wc -l"),
    "cryptex_os_usr_bin_count": sh("ls /System/Cryptexes/OS/usr/bin 2>/dev/null | wc -l"),
    "dsc_dirs": sh("ls -la /System/Volumes/Preboot/Cryptexes/OS/System/Library/dyld/ 2>/dev/null | head -20"),
    "dsc_files": sh("ls -la /System/Volumes/Preboot/Cryptexes/OS/System/Library/dyld/*.dylddata 2>/dev/null | head"),
    "dsc_arch": sh("ls /System/Volumes/Preboot/Cryptexes/OS/System/Library/dyld/ 2>/dev/null"),
    "dyld_shared_cache_sys": sh("ls -la /System/Library/dyld/ 2>/dev/null | head"),
    "system_applications_count": sh("ls /System/Applications 2>/dev/null | wc -l"),
    "system_applications_util_count": sh("ls /System/Applications/Utilities 2>/dev/null | wc -l"),
    "system_applications_macos_bins": sh("ls /System/Applications/Utilities/*.app/Contents/MacOS/ 2>/dev/null | wc -l"),
    "system_library_frameworks_count": sh("ls /System/Library/Frameworks 2>/dev/null | wc -l"),
    "system_library_privateframeworks_count": sh("ls /System/Library/PrivateFrameworks 2>/dev/null | wc -l"),
    "system_library_commandlinetools": sh("ls /System/Library/PrivateFrameworks/Apple80211.framework/Versions/Current/Resources 2>/dev/null | head"),
}
res["applications_user"] = sh("ls /Applications 2>/dev/null | wc -l")

# --- sealed system volume evidence
res["seal"] = {
    "root_snapshot": sh("diskutil info / 2>/dev/null | grep -Ei 'snapshot|read-only|file system|volume name'"),
    "sip": sh("csrutil status 2>&1"),
    "sealed": sh("bless --getBoot 2>&1 | head -5"),
}
# --- tooling availability
res["tooling"] = {
    "file": sh("command -v file"),
    "lipo": sh("command -v lipo"),
    "otool": sh("command -v otool"),
    "codesign": sh("command -v codesign"),
    "pkgutil": sh("command -v pkgutil"),
    "brew": sh("command -v brew"),
    "port": sh("command -v port"),
    "nix": sh("command -v nix"),
    "nix_store": sh("ls /nix/store 2>/dev/null | wc -l"),
    "xcode_select": sh("xcode-select -p 2>&1"),
}
json.dump(res, open(os.path.join(os.path.dirname(__file__), "PROG-r1-macos-surface-probe.json"), "w"), indent=1)
print(json.dumps(res, indent=1))
