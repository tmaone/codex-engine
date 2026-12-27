#!/usr/bin/env python3
"""Runtime capability query — the deterministic capability interface (2-R79, protocol 34).

No model, no embeddings: the capability layer (protocol 34) is queried lexically over the
five built landscapes plus the protocol 31 curated 89:

  packages     CAPOP-managers.json   20 ops x 10 manager families (200 cells)
  system       CAPCENSUS-system.json service actions (10 x 3 init groups), knob ops (4 x 7),
                                     correspondence candidates (30)
  programs     CAPCENSUS-programs.json 53 verb x object classes, 5,094 member program@family
  development  CAPCENSUS-dev.json    39 toolchain classes, 806 member tool@family
  engine       CAPCENSUS-engine.json 10 verbs, profile levels
  curated      curated_bridges.json + CAP-gaps.json  the protocol 31 curated 89 (name,
                                     canonical program, per-family member/equivalence)

Commands (all deterministic, JSON with --json):

  resolve <text | verb object | capability:id> [--family F]   the capability record(s)
  intent "<NL text>" [--family F] [--top N]                    lexical resolution + abstain
  how <capability | NL text> [--family F]                      invocation template per family
  levels <capability | NL text>                                level census (L0-L3 per family x host)
  list --landscape programs|development|system|packages|engine|curated
  eval                                                         the ~40-case intent set

The lexical layer is a curated, traceable lexicon: verb-synonym table, object-noun table, cue
phrases per capability (written from the census definitions and the curated names), the census
definitions and the merged curated names as document tokens, a program/token index from the
census members, and an idf-weighted definition overlap.  2-R80 adds labelled overlays (dedupe
record, verb x object for records that carry none, the print-file cat family, the macOS shasum
member, the alpine column for the curated 89, system candidate forms from the protocol 33
enumerator census) and the evidence-derived paraphrase lexicon (capability_lexicon.json, built by
capability_lexicon.py from the T7 intent_example claims), scored as a second idf-weighted
document per capability.  Below the score threshold the query abstains (it never guesses).
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import statistics
import sys
import time
from collections import Counter, defaultdict

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BASE = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
CURATED_BRIDGES = os.path.join(REPO, "probes", "capabilities", "curated_bridges.json")
CARDS = os.path.join(REPO, "data", "cards")
CARDS_DEV = os.path.join(REPO, "data", "cards-development")
LEXICON = os.path.join(os.path.dirname(os.path.abspath(__file__)), "capability_lexicon.json")

FAMILIES = ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine", "macos"]
LANDSCAPES = ["packages", "system", "programs", "development", "engine", "curated"]
LEVEL_ORDER = {"L0": 0, "L1": 1, "L2": 2, "L3": 3}
STATUS_RANK = {"present": 0, "as_shipped": 0, "implemented": 0, "partial": 1, "by_equivalent": 1,
               "unconfirmed": 2, "absent": 3, "no_equivalent": 4}
MIN_SCORE = 1.7                  # accept threshold; below it the query abstains
STEM_SUFFIXES = ("ing", "ed", "es", "s")

STOP = set("""a an the to of in on for with and or by from into at as is it be this that my our your me i we
you do does can should would how what which where when there their its they them using use used via
please then than so such all any some each every""".split())

# --------------------------------------------------------------------------- text utilities


def qnorm(text: str) -> str:
    """lowercase, punctuation folded to spaces, hyphens kept, space-padded for phrase matching."""
    s = re.sub(r"[^a-z0-9._\-/]+", " ", str(text).lower())
    s = s.replace("/", " ")
    return " " + " ".join(s.split()) + " "


def stem(t: str) -> str:
    if len(t) > 4 and t.endswith("ies"):
        return t[:-3] + "y"
    if len(t) > 5 and t.endswith("ing"):
        return t[:-3]
    if len(t) > 4 and t.endswith("ed"):
        return t[:-2]
    if len(t) > 4 and t.endswith("es") and (t[:-2].endswith(("s", "x", "z")) or t.endswith("ches")):
        return t[:-2]
    if len(t) > 4 and t.endswith("s") and not t.endswith(("ss", "us", "is")):
        return t[:-1]
    return t


def tokens(text: str, keep_stop: bool = False) -> list:
    out = []
    for w in re.findall(r"[a-z0-9]+", str(text).lower()):
        if len(w) < 2 or (not keep_stop and w in STOP):
            continue
        out.append(stem(w))
    return out


# --------------------------------------------------------------------------- curated lexicon
# canonical verb -> surface forms (single tokens or phrases, lowercase, hyphens kept)
VERB_SYN = {
    "search": ["search", "find", "look up", "look for", "grep", "match", "locate", "regex", "pattern"],
    "install": ["install", "add", "get", "setup", "set up", "deploy", "provision", "put"],
    "remove": ["remove", "uninstall", "delete", "purge", "erase", "drop", "get rid of"],
    "upgrade": ["upgrade", "update", "dist-upgrade", "full-upgrade"],
    "list": ["list", "enumerate", "show all", "display all", "ls"],
    "restart": ["restart", "reboot", "bounce", "cycle"],
    "start": ["start", "launch", "bring up", "boot"],
    "stop": ["stop", "halt", "shut down", "kill"],
    "enable": ["enable", "activate", "turn on"],
    "disable": ["disable", "deactivate", "turn off"],
    "reload": ["reload", "re-read", "reread"],
    "compress": ["compress", "squeeze", "gzip", "zip", "xz", "zstd", "bzip2", "pack"],
    "decompress": ["decompress", "gunzip", "uncompress", "expand"],
    "archive": ["archive", "bundle"],
    "extract": ["extract", "untar", "unpack", "unzip"],
    "compile": ["compile", "cc"],
    "build": ["build", "cmake", "compile"],
    "test": ["test", "tests", "test suite", "run tests"],
    "hash": ["hash", "checksum", "digest", "md5", "sha256", "sha"],
    "create": ["create", "make", "new", "mkdir", "touch", "generate", "init", "initialise", "initialize"],
    "copy": ["copy", "duplicate", "cp"],
    "move": ["move", "rename", "mv"],
    "edit": ["edit", "modify", "substitute", "replace", "patch", "sed", "change"],
    "convert": ["convert", "transform", "transcode"],
    "compare": ["compare", "diff", "difference", "differences", "differ"],
    "count": ["count", "how many"],
    "sort": ["sort", "order", "shuffle", "randomise", "randomize"],
    "cut": ["cut", "split", "join", "fields", "columns"],
    "set": ["set", "configure", "assign", "write", "change", "change the"],
    "get": ["get", "read", "print", "show", "display", "inspect", "view", "dump", "report"],
    "persist": ["persist", "permanent", "make permanent", "at boot", "on boot", "across reboots",
                "survive reboot", "survive reboots", "boot time", "boot-time", "after reboot"],
    "download": ["download", "fetch"],
    "upload": ["upload", "publish"],
    "status": ["status", "state"],
    "logs": ["logs", "log", "journal"],
    "mount": ["mount", "unmount", "umount"],
    "find": ["find", "walk", "locate"],
    "identify": ["identify", "file type"],
    "stat": ["stat", "metadata", "inode"],
    "signal": ["signal", "kill"],
    "run": ["run", "execute"],
    "lint": ["lint", "linter", "static analysis"],
    "format": ["format", "reformat", "style"],
    "debug": ["debug", "debugger"],
    "profile": ["profile", "profiling", "profiler"],
    "trace": ["trace", "strace"],
    "link": ["link", "linker", "ld"],
    "assemble": ["assemble", "assembly", "assembler"],
    "commit": ["commit"],
    "stage": ["stage", "index"],
    "clone": ["clone"],
    "push": ["push"],
    "fetch": ["pull", "fetch"],
    "branch": ["branch"],
    "merge": ["merge", "rebase", "cherry-pick", "cherry pick"],
    "tag": ["tag"],
    "publish": ["publish", "release", "upload"],
    "package": ["package", "deb", "rpm", "artifact"],
    "strip": ["strip"],
    "index": ["index", "ctags", "tags file"],
    "translate": ["translate", "gettext", "i18n"],
    "preprocess": ["preprocess", "cpp", "macros"],
    "measure": ["measure", "coverage", "gcov"],
    "resolve": ["resolve", "lock file"],
    "sign": ["sign", "signature"],
    "date-time": ["date", "time"],
    "host-name": ["hostname", "host name"],
    "manage": ["manage", "handle", "maintain"],
    "query": ["query", "look up"],
    "verify": ["verify", "check", "validate"],
    "clean": ["clean", "clear", "purge"],
    "hold": ["hold", "pin", "lock", "freeze"],
    "refresh": ["refresh", "update the index", "reload"],
    "rollback": ["rollback", "undo", "revert", "downgrade"],
    "export": ["export", "save", "dump"],
    "autoremove": ["autoremove", "prune", "remove unused"],
    "append": ["append"],
    "route": ["route"],
    "resolve-intent": ["resolve an intent"],
    "explain": ["explain"],
    "diff": ["diff", "compare"],
    "stats": ["stats", "statistics", "counts"],
    "validate": ["validate"],
    "assemble-card": ["assemble a card"],
    "query-graph": ["query the graph"],
    # ---- 2-R80: verbs the curated-only / candidate records needed (curated ids are not all
    # verb-object; the overlay assigns the verb the curated name implies)
    "change": ["change", "chmod", "chown", "chgrp", "alter"],
    "encode": ["encode", "decode", "base64"],
    "connect": ["connect", "ssh", "log in", "login"],
    "open": ["open", "launch"],
    "speak": ["speak", "say", "aloud"],
    "store": ["store", "save", "keep secret"],
    "sleep": ["sleep", "wait", "pause", "delay"],
    "page": ["page", "pager"],
}

# canonical object -> surface forms
OBJ_SYN = {
    "package": ["package", "packages", "pkg", "pkgs", "software", "app", "application"],
    "all-packages": ["all packages", "everything", "the whole system", "system packages", "all installed packages"],
    "package-repository": ["repository", "repositories", "repo", "repos", "source", "sources", "channel",
                           "tap", "ppa", "package source"],
    "package-index": ["index", "package index", "metadata", "package lists", "package list"],
    "package-cache": ["cache", "package cache", "download cache", "cached packages", "cached files"],
    "package-integrity": ["package integrity", "integrity", "package database", "dependencies"],
    "package-history": ["history", "transaction history", "transaction log"],
    "package-files": ["package files", "files owned", "file ownership", "package contents"],
    "package-reason": ["reason", "package reason"],
    "orphan-packages": ["orphans", "orphan packages", "unused packages", "unused dependencies"],
    "package-set": ["package set", "package list", "selection", "installed set"],
    "package-transaction": ["transaction", "transactions"],
    "service": ["service", "services", "daemon", "daemons", "unit", "units", "systemd service", "server process"],
    "knob": ["knob", "knobs", "setting", "settings", "parameter", "parameters", "sysctl", "sysctls",
             "tunable", "tunables", "preference", "preferences", "config value"],
    "config": ["config", "configuration", "setting", "settings", "sysctl", "sysctls", "knob",
               "parameter", "preference"],
    "file": ["file", "files", "document", "documents"],
    "file-tree": ["directory", "directories", "folder", "folders", "tree", "dir", "dirs", "filesystem tree"],
    "text": ["text", "line", "lines", "string", "strings", "pattern", "patterns", "regex",
             "regular expression", "content", "word", "words"],
    "archive": ["archive", "archives", "tarball", "tarballs", "tar", "zip"],
    "process": ["process", "processes", "pid", "program instance"],
    "device": ["device", "devices", "disk", "disks", "block device", "partition", "partitions", "filesystem"],
    "mount": ["mount", "mounts", "mounted filesystem", "fstab"],
    "user": ["user", "users", "account", "accounts", "group", "groups", "password"],
    "commit": ["commit", "commits", "revision", "revisions", "commit log"],
    "repo": ["repo", "repository", "git repository", "working tree"],
    "branch": ["branch", "branches"],
    "test": ["test", "tests", "test suite", "unit tests"],
    "source": ["source", "sources", "code", "c source", "source file"],
    "binary": ["binary", "binaries", "executable", "executables", "object file", "object files"],
    "doc": ["documentation", "docs", "manual"],
    "message": ["message", "messages", "message catalog", "catalog"],
    "symbol": ["symbol", "symbols", "symbol table"],
    "dependency": ["dependency", "dependencies", "library", "libraries", "module", "modules"],
    "intent": ["intent", "request", "task"],
    "graph": ["graph", "nodes", "edges", "knowledge graph"],
    "ledger": ["ledger", "claims", "claim"],
    "snapshot": ["snapshot", "snapshots", "release", "releases"],
    "card": ["card", "cards", "matrix", "census"],
    "chain": ["chain", "provenance", "lineage"],
    "socket": ["port", "ports", "socket", "sockets", "listener", "listeners", "open ports"],
    "route": ["route", "routes", "routing table", "gateway"],
    "job": ["job", "jobs", "cron", "crontab", "timer", "timers", "schedule", "scheduled job"],
    "firewall": ["firewall", "rules", "nftables", "iptables", "pf"],
    "boot": ["boot", "bootloader", "boot entry", "boot entries", "grub"],
    # ---- 2-R80 objects for the curated-only and candidate records (2-R79 §5 listed the gap)
    "disk-space": ["disk space", "space", "free space", "available space", "storage", "capacity",
                   "filesystem", "disk"],
    "memory": ["memory", "ram", "swap", "memory usage", "free memory", "available memory"],
    "permission": ["permission", "permissions", "mode", "file mode", "permission bits", "executable"],
    "owner": ["owner", "ownership", "file owner", "chown"],
    "group": ["group", "group ownership", "file group", "chgrp"],
    "xattr": ["xattr", "xattrs", "extended attribute", "extended attributes", "file attributes"],
    "env": ["environment", "environment variable", "environment variables", "env"],
    "locale": ["locale", "timezone", "time zone", "language", "regional settings"],
    "dns": ["dns", "resolver", "nameserver", "name server", "dns server"],
    "rule": ["rule", "rules", "policy rules"],
    "log": ["log", "logs", "syslog", "journald", "rsyslog"],
    "host": ["host", "remote host", "server", "machine"],
    "encoding": ["encoding", "base64", "character encoding", "encoded text"],
    "lines": ["line", "lines", "first lines", "last lines"],
    "output": ["output", "stdout", "standard output"],
    "args": ["argument", "arguments", "args", "command line arguments", "xargs"],
    "temp": ["temp", "temporary file", "temporary directory", "temp file", "tmp"],
    "command": ["command", "program", "command path", "executable path"],
    "info": ["info", "information", "version", "kernel version", "system information"],
    "time": ["time", "duration", "elapsed time", "execution time", "timing"],
    "path": ["path", "absolute path", "canonical path", "realpath"],
    "pager": ["pager", "page", "long output"],
    "clipboard": ["clipboard", "pasteboard", "system clipboard"],
    "url": ["url", "uri", "web page", "link", "file or url"],
    "code": ["code", "binary", "executable", "artifact"],
    "plist": ["plist", "property list", "defaults", "settings store"],
    "settings": ["settings", "preference", "preferences", "defaults", "plist"],
    "speech": ["speech", "text to speech", "voice", "spoken text"],
    "secret": ["secret", "secrets", "password", "keychain", "credential"],
    "script": ["script", "scripting", "applescript", "automation", "application"],
    "screen": ["screen", "screenshot", "screen capture", "display"],
    "connectivity": ["connectivity", "ping", "icmp", "reachability", "icmp echo"],
    "diagnostic": ["diagnostic", "diagnostics", "bundle", "support bundle", "diagnostic bundle"],
    "link": ["link", "links", "symlink", "symlinks", "hard link", "symbolic link"],
    "sleep": ["sleep", "idle", "awake", "suspend"],
    "label": ["label", "labels", "mac label", "security label"],
}

# curated 89 ids that are subsumed by a census class (protocol 34 §1.1: one id, one meaning)
ALIAS_CURATED = {
    "capability:hash-sha256": "capability:hash-file",
    "capability:hash-md5": "capability:hash-file",
    "capability:compress-gzip": "capability:compress-data",
    "capability:compress-xz": "capability:compress-data",
    "capability:compress-bzip2": "capability:compress-data",
    "capability:compress-zstd": "capability:compress-data",
    "capability:convert-charset": "capability:convert-file",
    "capability:http-fetch": "capability:download-url",
    "capability:archive-tar": "capability:create-archive",
    "capability:archive-unzip": "capability:extract-archive",
    "capability:build-make": "capability:build-project",
    "capability:compile-c": "capability:compile-source",
    "capability:diff-text": "capability:compare-text",
    "capability:apply-patch": "capability:edit-file",
    "capability:line-field-process": "capability:cut-fields",
    "capability:stream-edit-text": "capability:edit-file",
    "capability:shuffle-lines": "capability:sort-lines",
    "capability:touch-file": "capability:create-file",
    "capability:system-update": "capability:upgrade-all-packages",
    "capability:net-socket-list": "capability:socket-list",
    "capability:kernel-module-control": "capability:kernel-module-control",
    # 2-R80: curated `extended-attrs` and the system candidate `file-xattr` are the same intent
    # (get or set extended file attributes); the census candidate id is canonical.
    "capability:extended-attrs": "capability:file-xattr",
}

# 2-R80 dedupe record: ids that are one intent in two layers (the record keeps a note; the alias
# map above is the machine-readable form).  The 2-R79 report listed both as duplicates.
DEDUPE_NOTES = {
    "capability:socket-list": {
        "canonical": "capability:socket-list",
        "merged": ["capability:net-socket-list"],
        "reason": "curated 89 id net-socket-list and system candidate socket-list are the same intent "
                  "(list open network sockets); curated id aliased to the candidate id, one record",
    },
    "capability:file-xattr": {
        "canonical": "capability:file-xattr",
        "merged": ["capability:extended-attrs"],
        "reason": "curated 89 id extended-attrs and system candidate file-xattr are the same intent "
                  "(get or set extended file attributes); curated id aliased to the candidate id",
    },
    "capability:disk-free-space": {
        "canonical": "capability:disk-free-space",
        "merged": [],
        "reason": "same id in the curated 89 and the system correspondence candidate (storage.mounts): "
                  "merged into one record (curated layer + candidate details), no second id",
    },
    "capability:block-device-list": {"canonical": "capability:block-device-list", "merged": [],
                                     "reason": "same id in the programs class, curated 89 and the system candidate: one record"},
    "capability:current-user": {"canonical": "capability:current-user", "merged": [],
                                "reason": "same id in the curated 89 and the system candidate: one record"},
    "capability:date-time": {"canonical": "capability:date-time", "merged": [],
                             "reason": "same id in the programs class, curated 89 and the system candidate: one record"},
    "capability:env-vars": {"canonical": "capability:env-vars", "merged": [],
                            "reason": "same id in the curated 89 and the system candidate: one record"},
}

# 2-R80 verb x object overlay: the curated-only and system-candidate records carry no verb/object
# pair (2-R79 §5 "system candidates lack forms"; their scorer lost the verb + object points).  The
# overlay names each one with an existing canonical verb + object (the curated name is not always
# verb-object: disk-free-space, mount-list, socket-list are noun-noun or noun-verb).
VERB_OBJECT = {
    # system correspondence candidates
    "capability:audit-rules": ("list", "rule"),
    "capability:auth-config": ("get", "config"),
    "capability:boot-config": ("get", "boot"),
    "capability:current-user": ("get", "user"),
    "capability:diagnostic-bundle": ("create", "diagnostic"),
    "capability:directory-binding": ("manage", "user"),
    "capability:disk-free-space": ("get", "disk-space"),
    "capability:dns-config": ("get", "dns"),
    "capability:env-vars": ("get", "env"),
    "capability:file-xattr": ("get", "xattr"),
    "capability:firewall-rules": ("list", "firewall"),
    "capability:locale-config": ("get", "locale"),
    "capability:log-config": ("get", "log"),
    "capability:mac-policy": ("get", "policy"),
    "capability:mount-list": ("list", "mount"),
    "capability:network-config": ("get", "config"),
    "capability:package-verify": ("verify", "package"),
    "capability:privilege-rules": ("list", "rule"),
    "capability:route-list": ("list", "route"),
    "capability:schedule-list": ("list", "job"),
    "capability:secure-boot-state": ("get", "boot"),
    "capability:socket-list": ("list", "socket"),
    "capability:sos": ("create", "diagnostic"),
    "capability:volume-snapshot": ("create", "snapshot"),
    # curated-only records
    "capability:link-files": ("create", "link"),
    "capability:change-mode": ("change", "permission"),
    "capability:change-owner": ("change", "owner"),
    "capability:change-group": ("change", "group"),
    "capability:encode-base64": ("encode", "encoding"),
    "capability:host-name": ("get", "host"),
    "capability:disk-usage": ("get", "disk-space"),
    "capability:memory-usage": ("get", "memory"),
    "capability:net-icmp-ping": ("verify", "connectivity"),
    "capability:remote-shell": ("connect", "host"),
    "capability:text-translate": ("translate", "text"),
    "capability:head-lines": ("get", "lines"),
    "capability:tail-lines": ("get", "lines"),
    "capability:tee-output": ("write", "output"),
    "capability:run-args": ("run", "args"),
    "capability:make-temp": ("create", "temp"),
    "capability:locate-command": ("locate", "command"),
    "capability:system-info": ("get", "info"),
    "capability:sleep-wait": ("sleep", "sleep"),
    "capability:time-command": ("measure", "time"),
    "capability:resolve-path": ("resolve", "path"),
    "capability:pager": ("page", "pager"),
    "capability:man-page-view": ("get", "doc"),
    "capability:clipboard-copy": ("copy", "clipboard"),
    "capability:clipboard-paste": ("get", "clipboard"),
    "capability:open-file-url": ("open", "url"),
    "capability:shared-lib-deps": ("list", "dependency"),
    "capability:code-sign": ("sign", "code"),
    "capability:plist-edit": ("edit", "plist"),
    "capability:os-version": ("get", "info"),
    "capability:settings-store-write": ("set", "settings"),
    "capability:text-to-speech": ("speak", "speech"),
    "capability:keychain-secret-store": ("store", "secret"),
    "capability:desktop-script-bridge": ("run", "script"),
    "capability:spotlight-content-search": ("search", "text"),
    "capability:mandatory-access-control-label": ("set", "label"),
    "capability:prevent-sleep": ("hold", "sleep"),
    "capability:code-sign-assessment": ("verify", "code"),
    "capability:screen-capture": ("create", "screen"),
}

# 2-R80 member overlays (function → member names), applied on top of the built records:
#   print-file: the programs census has no canonical member and its top member was `df`
#     (9-family tie); the cat family is added as canonical members (cat/tac/more/less/head/tail)
#     where the family snapshot ships the program (macOS has no tac).
#   curated family fixes: the protocol 31 curated layer records sha256sum on macOS; the census
#     and the curated bridge's own member list know shasum (and sha256) — the macOS member is
#     corrected to shasum (partial equivalence, -a 256).
MEMBER_OVERLAY = {
    "capability:print-file": {
        "canonical": "cat",
        "members": ["cat", "more", "less", "head", "tail", "tac"],
        "curated_id": "capability:print-file",
        "name": "print file contents to standard output",
        "source": "cat family (cat/tac/more/less/head/tail) named as the print-file canonical family",
    },
}
CURATED_FAMILY_FIX = {
    ("capability:hash-sha256", "macos"): {
        "member": "shasum", "equivalence": "partial", "status": "by_equivalent",
        "note": "2-R80: macOS member is shasum -a 256 (Perl wrapper, same '<hash>  <file>' output); "
                "curated_bridges also lists sha256 (macOS wrapper). The 2026-12-26 curated column said "
                "sha256sum on macOS; the census and the bridge member list say shasum.",
    },
}

# cue phrases (normalised: lowercase, hyphens kept) -> capability id.  A phrase of two or more
# tokens is a strong cue (+1.2); a single token a weak one (+0.4).  Curated, written from the
# census definitions / curated names; the traceable part of the lexical layer.
CUES = {
    # ---- packages (2-R73 op matrix)
    "capability:install-package": ["install a package", "install package", "install packages", "add a package",
                                   "get a package", "apt install", "apt-get install", "dnf install",
                                   "dnf5 install", "pacman -s", "apk add", "brew install", "zypper install",
                                   "nix-env -i", "emerge", "yum install"],
    "capability:remove-package": ["remove a package", "uninstall a package", "uninstall", "remove packages",
                                  "purge a package", "delete a package", "apt remove", "dnf remove",
                                  "pacman -r", "apk del", "brew uninstall", "zypper remove"],
    "capability:upgrade-all-packages": ["upgrade all", "update all", "upgrade everything", "upgrade the system",
                                        "system update", "dist-upgrade", "full-upgrade", "update packages",
                                        "upgrade all packages", "pacman -syu", "apt upgrade", "apt-get upgrade",
                                        "dnf upgrade"],
    "capability:upgrade-package": ["upgrade a package", "upgrade one package", "update a package",
                                   "upgrade one", "upgrade package"],
    "capability:search-package": ["search for a package", "search a package", "find a package", "search packages",
                                  "search the repositories", "look for a package", "apt-cache search"],
    "capability:describe-package": ["package info", "info about a package", "describe a package", "package details",
                                    "show the version of a package", "apt show", "apt-cache show"],
    "capability:list-installed-packages": ["list installed", "installed packages", "list packages",
                                           "which packages are installed", "list the installed packages",
                                           "dpkg -l", "pacman -q"],
    "capability:add-package-repository": ["add a repository", "add a repo", "add repository", "add a ppa",
                                          "add a tap", "enable a repository", "add a channel"],
    "capability:remove-package-repository": ["remove a repository", "remove a repo", "delete a repository",
                                             "remove repository", "drop a repository"],
    "capability:refresh-package-index": ["update the package index", "refresh the index", "update package lists",
                                         "apt update", "apt-get update", "refresh package", "update the index",
                                         "reload the package index", "refresh the package index", "dnf check-update"],
    "capability:clean-package-cache": ["clean the cache", "clear the cache", "clean cache", "clean package cache",
                                       "remove cached packages", "clean up downloaded packages", "apt clean"],
    "capability:verify-package-integrity": ["verify packages", "check package integrity", "package integrity",
                                            "verify the package database", "broken dependencies", "verify package"],
    "capability:hold-package": ["hold a package", "pin a package", "lock a package", "freeze a package",
                                "prevent an upgrade", "apt-mark hold"],
    "capability:package-history": ["package history", "transaction history", "package log", "undo the last transaction",
                                   "history of transactions", "apt history"],
    "capability:explain-package-reason": ["why is a package installed", "why is it installed", "what requires",
                                          "package reason", "why a package is installed", "apt-cache rdepends"],
    "capability:list-package-files": ["which package owns", "package owns", "files of a package", "package files",
                                      "what package provides a file", "dpkg -s", "list the files of a package"],
    "capability:autoremove-orphans": ["autoremove", "remove orphans", "orphaned packages", "remove unused packages",
                                      "remove unused dependencies", "apt autoremove", "clean up unused packages"],
    "capability:build-package-from-source": ["build a package from source", "build from source", "compile a package",
                                             "build a package", "ebuild", "makepkg"],
    "capability:rollback-package-transaction": ["rollback", "undo a transaction", "downgrade", "revert a package",
                                                "undo an upgrade", "roll back", "rollback a transaction"],
    "capability:export-import-package-set": ["export the package list", "import a package list",
                                             "save installed packages", "restore packages", "package list file",
                                             "export packages", "export a package set"],
    # ---- system service actions (2-R75)
    "capability:service-restart": ["restart a service", "restart the service", "restart service",
                                   "systemctl restart", "rc-service restart", "restart the daemon",
                                   "restart a daemon", "bounce a service"],
    "capability:service-start": ["start a service", "start the service", "start service", "systemctl start",
                                 "rc-service start", "launchctl load", "bring up a service"],
    "capability:service-stop": ["stop a service", "stop the service", "stop service", "systemctl stop",
                                "rc-service stop", "launchctl unload"],
    "capability:service-reload": ["reload a service", "reload the service", "reload service", "systemctl reload",
                                  "reload configuration"],
    "capability:service-enable": ["enable a service", "enable a service at boot", "start at boot", "enable at boot",
                                  "systemctl enable", "rc-update add", "enable the service"],
    "capability:service-disable": ["disable a service", "disable at boot", "systemctl disable", "disable the service"],
    "capability:service-status": ["service status", "status of a service", "is a service running", "systemctl status",
                                  "check a service", "is the service running"],
    "capability:service-list": ["list services", "list all services", "list the services", "systemctl list-units",
                                "list service units"],
    "capability:service-logs": ["service logs", "service log", "logs of a service", "journal of a service",
                                "journalctl -u", "read the log of a service"],
    "capability:service-mask": ["mask a service", "mask service", "prevent a service from starting"],
    # ---- system knob ops
    "capability:knob-get": ["read a sysctl", "read a sysctl value", "sysctl value", "show a sysctl",
                            "get a knob", "read the value of a knob", "defaults read", "sysctl net."],
    "capability:knob-set": ["set a sysctl", "sysctl -w", "set a knob", "change a sysctl", "write a sysctl",
                            "set the value of a knob", "defaults write", "change a kernel parameter"],
    "capability:knob-persist": ["at boot", "on boot", "across reboots", "survive reboot", "survive reboots",
                                "after reboot", "make permanent", "make it permanent", "permanently",
                                "persist a sysctl", "persistent sysctl", "sysctl.d", "keep across reboot",
                                "set a sysctl at boot", "at boot time", "boot time"],
    "capability:knob-list": ["list sysctls", "list the knobs", "enumerate the knobs", "sysctl -a",
                             "list all sysctls", "all kernel parameters", "defaults domains"],
    # ---- programs (2-R75 census)
    "capability:regex-search-text": ["search text", "search text in files", "search for a pattern", "grep",
                                     "regular expression", "regex", "search inside files", "find a pattern",
                                     "match a pattern", "grep -r", "grep -rn"],
    "capability:search-file": ["search files", "find files by content", "search file names", "search a file"],
    "capability:find-files": ["find files", "walk the directory tree", "find by name", "find files matching",
                              "find . -name", "find a file by name"],
    "capability:compress-data": ["compress a file", "compress a tarball", "compress the file", "compress",
                                 "gzip a file", "xz a file", "zstd", "bzip2", "shrink a file", "squeeze"],
    "capability:decompress-data": ["decompress", "decompress a file", "gunzip", "uncompress", "decompress a gzip"],
    "capability:create-archive": ["create an archive", "create a tar", "create a tarball",
                                  "make a tarball", "create a tar archive", "pack a directory", "archive the directory",
                                  "bundle files", "tar -czf", "tar -cf", "czvf", "create archive"],
    "capability:extract-archive": ["extract an archive", "extract the archive", "extract a tar", "untar",
                                   "unpack an archive", "unzip a tar", "tar -xzf", "tar -xf", "xzvf", "extract files",
                                   "extract a tar archive", "extract the tar", "extract tar", "extract",
                                   "xzf", "xjf", "tar -tzf", "tzf", "tvf", "list the archive"],
    "capability:hash-file": ["checksum", "checksum of a file", "hash a file", "md5", "sha256", "sha-256",
                             "digest", "verify a checksum", "sha256sum", "md5sum", "compute a hash"],
    "capability:list-directory": ["list the files", "list files", "list a directory", "list directory",
                                  "contents of a directory", "list the directory", "ls -la", "ls -l"],
    "capability:copy-files": ["copy a file", "copy files", "copy a directory", "copy the directory",
                              "copy a directory and everything", "cp -r"],
    "capability:move-rename": ["move a file", "rename a file", "move files", "rename", "move the file"],
    "capability:remove-files": ["delete a file", "remove a file", "delete files", "remove files", "rm a file"],
    "capability:remove-directory": ["remove a directory", "delete a directory", "remove the directory", "rmdir",
                                    "delete a folder"],
    "capability:make-directory": ["create a directory", "make a directory", "new directory", "mkdir",
                                  "create the directory"],
    "capability:create-file": ["create a file", "touch", "new file", "empty file", "create an empty file"],
    "capability:edit-file": ["edit a file", "replace text", "substitute", "in-place edit", "modify a file",
                             "find and replace", "edit in place", "substitute text"],
    "capability:print-file": ["print a file", "print the contents", "show the contents", "cat a file",
                              "display the contents", "dump a file"],
    "capability:stat-file": ["file metadata", "file size", "metadata of a file", "permissions of a file", "stat",
                             "inode"],
    "capability:identify-file-type": ["file type", "what kind of file", "check the file type", "identify a file"],
    "capability:convert-file": ["convert a file", "convert the encoding", "character set", "iconv", "transcode"],
    "capability:compare-text": ["compare two files", "diff two files", "differences between files", "compare files",
                                "diff files"],
    "capability:sort-lines": ["sort lines", "sort a file", "sort the lines", "sort the output", "sort"],
    "capability:cut-fields": ["cut a field", "extract columns", "split fields", "select fields", "print a column",
                              "awk"], 
    "capability:count-lines": ["count lines", "count words", "word count", "how many lines", "number of lines",
                               "wc -l"],
    "capability:list-processes": ["list processes", "running processes", "process list", "what is running",
                                  "list the processes", "ps aux", "ps -ef", "ps"],
    "capability:signal-process": ["kill a process", "send a signal", "kill -9", "terminate a process"],
    "capability:disk-usage": ["disk usage", "check disk usage", "how much disk space", "size of a directory",
                              "space used", "disk space used", "du -sh"],
    "capability:disk-free-space": ["free disk space", "free space", "available space", "disk free", "df -h",
                                   "free space on disk"],
    "capability:memory-usage": ["memory usage", "free memory", "ram usage"],
    "capability:list-users": ["list users", "list the users", "list user accounts"],
    "capability:create-user": ["create a user", "add a user", "new user", "useradd", "create a user account"],
    "capability:modify-user": ["change a password", "modify a user", "add a user to a group", "usermod",
                               "change a user"],
    "capability:mount-filesystem": ["mount a filesystem", "mount a drive", "unmount", "mount the disk", "umount"],
    "capability:net-interface-config": ["network interfaces", "configure an interface", "list interfaces",
                                        "ip address", "ip addr"],
    "capability:socket-list": ["open ports", "list open ports", "listening ports", "open sockets",
                               "listening sockets", "which ports are open", "ss -tulpn", "ss -tuln", "ss"],
    "capability:download-url": ["download a file", "download a url", "fetch a url", "download the file"],
    "capability:kernel-module-control": ["kernel module", "load a module", "modprobe", "load a kernel module"],
    "capability:date-time": ["current date", "what time is it", "system date", "set the date", "date and time",
                             "current time"],
    "capability:block-device-list": ["list disks", "block devices", "list block devices", "lsblk", "list the disks"],
    "capability:check-device": ["check a filesystem", "fsck", "repair a filesystem"],
    "capability:host-name": ["hostname", "host name"],
    "capability:current-user": ["who am i", "current user", "whoami", "which user am i"],
    "capability:system-info": ["kernel version", "uname", "system information"],
    "capability:env-vars": ["environment variable", "environment variables", "print environment"],
    "capability:locate-command": ["where is a command", "path of a command", "which command", "where is the binary",
                                  "which", "whereis"],
    "capability:change-mode": ["chmod", "change permissions", "make executable", "file permissions"],
    "capability:change-owner": ["chown", "change the owner"],
    "capability:change-group": ["chgrp", "change the group"],
    "capability:man-page-view": ["manual page", "man page", "read the manual"],
    "capability:manage-package": ["manage packages", "package management", "package manager"],
    "capability:mount-list": ["list mounts", "mounted filesystems", "show mounts", "list mounted filesystems",
                              "mount points"],
    "capability:route-list": ["routing table", "list routes", "ip route", "default gateway"],
    "capability:schedule-list": ["list cron jobs", "scheduled jobs", "list the scheduled jobs", "crontab -l",
                                 "list timers", "list the timers", "crontab"],
    "capability:firewall-rules": ["firewall rules", "list firewall rules", "nftables", "iptables", "pf rules"],
    "capability:boot-config": ["boot entries", "bootloader configuration", "boot configuration", "grub"],
    "capability:kernel-module-list": ["list kernel modules", "lsmod", "loaded modules"],
    "capability:log-config": ["log configuration", "journald config", "rsyslog config"],
    "capability:locale-config": ["locale", "set the locale", "timezone", "time zone"],
    "capability:dns-config": ["dns configuration", "resolver configuration", "dns servers"],
    "capability:auth-config": ["authentication configuration", "pam configuration"],
    "capability:audit-rules": ["audit rules", "auditd rules"],
    "capability:secure-boot-state": ["secure boot", "secure boot state"],
    "capability:file-xattr": ["extended attributes", "extended attribute", "xattr"],
    "capability:plist-edit": ["plist", "property list", "defaults domain"],
    "capability:open-file-url": ["open a url", "open a file with the default app", "default handler"],
    "capability:screen-capture": ["screenshot", "capture the screen", "screen capture"],
    "capability:text-to-speech": ["text to speech", "speak text", "say something"],
    "capability:clipboard-copy": ["copy to clipboard", "put on the clipboard", "pbcopy"],
    "capability:clipboard-paste": ["paste from clipboard", "read the clipboard", "pbpaste"],
    "capability:remote-shell": ["remote shell", "connect to a host", "ssh into", "log in to a remote host"],
    "capability:code-sign": ["codesign", "sign code", "code signing"],
    "capability:os-version": ["os version", "sw_vers", "macos version", "system version"],
    "capability:encode-base64": ["base64", "encode base64", "decode base64"],
    "capability:shuffle-lines": ["shuffle lines", "random order", "randomise the lines"],
    "capability:pager": ["pager", "page through", "less"],
    "capability:make-temp": ["temporary file", "temp file", "temporary directory"],
    "capability:run-args": ["xargs", "run a command on each"],
    "capability:tee-output": ["write to a file and stdout", "tee output"],
    "capability:tail-lines": ["last lines", "tail -f", "follow a log", "last 20 lines", "last lines of",
                              "last lines of a log", "last lines of the log", "of a log", "of the log", "tail"],
    "capability:head-lines": ["first lines", "first 20 lines", "head -n", "head", "first lines of",
                              "first lines of a file"],
    "capability:time-command": ["time a command", "how long a command takes", "measure the execution time"],
    "capability:sleep-wait": ["sleep", "wait a few seconds", "delay execution"],
    "capability:resolve-path": ["absolute path", "realpath", "canonical path"],
    "capability:text-translate": ["translate characters", "delete characters", "tr -d"],
    "capability:net-icmp-ping": ["ping a host", "icmp echo", "check connectivity"],
    # ---- development (2-R78 census)
    "capability:compile-source": ["compile a c file", "compile c", "compile source", "compile a source file",
                                  "compile the program", "compile this file", "compile a file", "gcc -c",
                                  "compile the code", "compile"],
    "capability:build-project": ["build the project", "build a project", "build with make", "compile the project",
                                 "makefile", "run make", "cmake build", "build the target", "build the program",
                                 "make install"],
    "capability:run-tests": ["run the tests", "run tests", "run the test suite", "test suite", "unit tests",
                             "run a test", "run the unit tests", "make test", "run test"],
    "capability:lint-code": ["lint", "lint the code", "linter", "static analysis", "check code style",
                             "lint the source"],
    "capability:format-code": ["format the code", "format code", "code formatter", "clang-format", "reformat",
                               "format the source"],
    "capability:debug-program": ["debug a program", "debugger", "step through", "debug the program", "gdb"],
    "capability:profile-program": ["profile a program", "profiler", "performance profile", "profile the program"],
    "capability:trace-program": ["trace system calls", "strace", "trace a program", "trace the program"],
    "capability:version-control-commit": ["git commit", "commit changes", "make a commit", "commit the changes",
                                          "record changes", "commit"],
    "capability:version-control-status": ["git status", "working tree status", "status of the repo", "repo status"],
    "capability:version-control-clone": ["clone a repository", "git clone", "clone repo", "clone the repository"],
    "capability:version-control-push": ["push commits", "git push", "push to remote", "push the branch"],
    "capability:version-control-fetch": ["git pull", "fetch from remote", "pull changes", "git fetch"],
    "capability:version-control-branch": ["create a branch", "switch branch", "git branch", "list branches"],
    "capability:version-control-log": ["git log", "commit history", "show the log", "history of commits"],
    "capability:version-control-diff": ["git diff", "show changes", "diff the working tree"],
    "capability:version-control-stage": ["git add", "stage changes", "stage a file", "add to the index"],
    "capability:version-control-merge": ["git merge", "merge a branch", "rebase", "cherry-pick"],
    "capability:version-control-tag": ["git tag", "create a tag", "tag a release"],
    "capability:version-control-init": ["git init", "create a repository", "initialise a repository"],
    "capability:install-dependency": ["install a dependency", "pip install", "npm install", "install a module",
                                      "cargo add", "install a library", "install a package for", "install dependencies"],
    "capability:resolve-dependency": ["resolve dependencies", "lock file", "dependency versions", "resolve a version"],
    "capability:archive-object": ["create a static library", "ar rcs", "archive object files", "static library"],
    "capability:link-binary": ["link object files", "link a binary", "link the program", "linker"],
    "capability:assemble-object": ["assemble", "assembly", "assemble a file", "assembler"],
    "capability:inspect-object-file": ["inspect an object file", "readelf", "elf headers", "objdump",
                                       "disassemble", "inspect a binary"],
    "capability:symbols-list": ["list symbols", "symbol table", "nm", "list the symbols"],
    "capability:strip-symbols": ["strip symbols", "strip a binary", "strip the binary"],
    "capability:strings-extract": ["extract strings", "printable strings", "extract the strings"],
    "capability:preprocess-source": ["preprocess", "expand macros", "preprocess a source file"],
    "capability:generate-parser": ["generate a parser", "generate a lexer", "bison", "yacc", "flex", "parser generator"],
    "capability:measure-coverage": ["code coverage", "coverage report", "gcov", "measure coverage",
                                    "measure the coverage"],
    "capability:package-artifact": ["build a deb", "package the artifact", "make a deb", "build a package artifact"],
    "capability:sign-artifact": ["sign a package", "sign the artifact", "gpg sign", "sign a release"],
    "capability:publish-artifact": ["publish an artifact", "upload the package", "release to a registry"],
    "capability:generate-docs": ["generate documentation", "doxygen", "build the docs", "generate the docs"],
    "capability:translate-messages": ["translate messages", "gettext", "message catalog"],
    "capability:index-symbols": ["build a tags file", "ctags", "symbol index"],
}

PROGRAM_ENDINGS = ("get", "ctl", "tool", "init", "conf", "list")
KNOB_ORDER = {"sysctl": 0, "sysctl-d": 1, "defaults": 2, "modprobe-param": 3, "kconfig": 4,
              "nix-option": 5, "proc-sys": 6}


# --------------------------------------------------------------------------- index


def _load(name):
    with open(os.path.join(BASE, name)) as fh:
        return json.load(fh)


def fam_rank(lvl):
    return LEVEL_ORDER.get(lvl or "L0", 0)


class CapabilityIndex:
    """In-memory deterministic index over the capability layer (protocol 34 stores)."""

    def __init__(self, base=None, cards=None, cards_dev=None, use_lexicon=True):
        self.base = base or BASE
        self.cards_dir = cards or CARDS
        self.cards_dev_dir = cards_dev or CARDS_DEV
        self.use_lexicon = use_lexicon
        self._card_cache = {}
        self._snap = {}
        self.caps = {}
        self.order = []
        self.program_index = defaultdict(set)       # program/tool name -> {capability ids}
        self.alias = dict(ALIAS_CURATED)
        self.curated_names = {}
        self.curated_canonical = {}
        self.notes = []
        self.cand_forms = {}
        self.lexicon = None
        t0 = time.perf_counter()
        self._load_curated()
        self._build_packages()
        self._build_system()
        self._build_programs()
        self._build_dev()
        self._build_engine()
        self._build_curated()
        self._discover_snapshots()
        self._apply_overlays()
        self._dedupe_notes()
        self.build_seconds = round(time.perf_counter() - t0, 3)
        self._build_lexicon()

    # ---- record plumbing
    def _rec(self, cid):
        if cid in self.caps:
            return self.caps[cid]
        rec = {"capability": cid, "verb": None, "object": None, "domain": None, "landscapes": [],
               "definition": "", "status": None, "preconditions": None, "effects": None,
               "config_surface": None, "levels": {}, "level_basis": None, "equivalents": {},
               "members": [], "details": {}, "evidence": [], "aliases": []}
        self.caps[cid] = rec
        self.order.append(cid)
        return rec

    @staticmethod
    def _split_id(cid, object_first=False):
        """capability:service-restart -> (verb, object); object_first for <object>-<verb> ids."""
        stem_ = cid.split(":", 1)[-1]
        if object_first:
            parts = stem_.split("-", 1)
            return (parts[1] if len(parts) > 1 else None), parts[0]
        verb, _, obj = stem_.partition("-")
        return verb, (obj or None)

    # ---- curated 89 (protocol 31)
    def _load_curated(self):
        self.bridges = {c["id"]: c for c in json.load(open(CURATED_BRIDGES))["capabilities"]}
        gaps = _load("CAP-gaps.json")
        self.curated_status = gaps.get("status_by_capability", {})

    def _build_curated(self):
        for cid, c in self.bridges.items():
            target = self.alias.get(cid, cid)
            self.curated_names[cid] = c.get("name", "")
            self.curated_canonical[cid] = c.get("canonical")
            self.program_index[c.get("canonical")].add(target)
            for m in c.get("members", []):
                self.program_index[m.get("name")].add(target)
        for cid, c in self.bridges.items():
            target = self.alias.get(cid, cid)
            rec = self._rec(target)
            rec["landscapes"].append("curated") if "curated" not in rec["landscapes"] else None
            rec.setdefault("curated_ids", []).append(cid)
            rec.setdefault("curated_names", {})[cid] = c.get("name", "")
            if c.get("canonical"):
                rec.setdefault("curated_canonical", {})[cid] = c["canonical"]
            # per-family presence from CAP-gaps status_by_capability
            status = self.curated_status.get(cid, {})
            for fam, st in status.items():
                if fam not in FAMILIES:
                    continue
                member = {"landscape": "curated", "family": fam, "tool": st.get("member"),
                          "status": st.get("status"), "equivalence": st.get("equivalence"),
                          "frame": st.get("frame"), "curated_id": cid}
                fix = CURATED_FAMILY_FIX.get((cid, fam))
                if fix:                                    # 2-R80 curated-layer correction
                    member.update({"tool": fix["member"], "equivalence": fix["equivalence"],
                                   "status": fix["status"], "note": fix["note"],
                                   "corrected": True})
                rec["members"].append(member)
            rec["details"].setdefault("curated", []).append({
                "id": cid, "name": c.get("name"), "canonical": c.get("canonical"),
                "note": c.get("note"), "aliased_to": target if target != cid else None,
                "members": c.get("members"),
            })
            if not rec["definition"]:
                rec["definition"] = c.get("name", "")
            if not rec["domain"]:
                rec["domain"] = "curated"
            rec["evidence"].append({"kind": "curated", "source": "capabilities/2026-12-26",
                                    "file": "probes/capabilities/curated_bridges.json"})
            if cid != target:
                rec["aliases"].append({"id": cid, "reason": "curated id subsumed by the census class"})
            if not rec.get("levels"):
                lv = {}
                for m in rec["members"]:
                    if m.get("landscape") != "curated" or not m.get("family"):
                        continue
                    st = m.get("status")
                    lvl = "L1" if st in ("as_shipped", "by_equivalent") else "L0"
                    if fam_rank(lv.get(m["family"], {}).get("level")) <= fam_rank(lvl):
                        lv[m["family"]] = {"level": lvl, "status": st}
                if lv:
                    rec["levels"] = lv
                    rec["level_census"] = self._census(lv)
                    rec["level_basis"] = ("derived from curated status (protocol 31: as_shipped/by_equivalent "
                                          "-> L1, gap/no_equivalent -> L0); no op-matrix level")

    # ---- 2-R80 overlays: dedupe record, verb x object, member overlay, alpine curated column
    def _family_programs(self, fam):
        cache = getattr(self, "_fam_progs", None)
        if cache is None:
            cache = self._fam_progs = {}
        if fam in cache:
            return cache[fam]
        d = self._snap.get(("cards", fam)) or self._snap.get(("cards-development", fam))
        names = set()
        if d and os.path.isdir(d):
            names = {n for n in os.listdir(d) if not n.startswith("_") and os.path.isdir(os.path.join(d, n))}
        cache[fam] = names
        return names

    def _apply_overlays(self):
        self.overlay_notes = {"verb_object": 0, "member_overlay": 0, "alpine_curated": 0,
                              "alpine_curated_without": 0, "curated_fix": 0}
        # (a) verb x object for the records that carry none (curated-only + system candidates)
        for cid, (verb, obj) in VERB_OBJECT.items():
            rec = self.caps.get(cid)
            if not rec or (rec.get("verb") and rec.get("object")):
                continue
            rec["verb"] = rec.get("verb") or verb
            rec["object"] = rec.get("object") or obj
            rec.setdefault("details", {}).setdefault("overlays", []).append({
                "kind": "verb_object", "verb": verb, "object": obj,
                "source": "2-R80 overlay: the curated name / candidate class axis names the pair"})
            self.overlay_notes["verb_object"] += 1
        # (b) member overlay: print-file <- cat family
        for cid, spec in MEMBER_OVERLAY.items():
            rec = self.caps.get(cid)
            if not rec:
                continue
            cids = rec.setdefault("curated_ids", [])
            if spec["curated_id"] not in cids:
                cids.append(spec["curated_id"])
            rec.setdefault("curated_canonical", {})[spec["curated_id"]] = spec["canonical"]
            rec.setdefault("curated_names", {})[spec["curated_id"]] = spec["name"]
            for fam in FAMILIES:
                progs = self._family_programs(fam)
                for name in spec["members"]:
                    if name not in progs:
                        continue
                    rec["members"].append({
                        "landscape": "curated", "family": fam, "tool": name,
                        "status": "as_shipped" if name == spec["canonical"] else "by_equivalent",
                        "equivalence": "full" if name == spec["canonical"] else "partial",
                        "frame": "member-overlay", "curated_id": spec["curated_id"],
                        "note": spec["source"],
                    })
                    self.program_index[name].add(cid)
                    self.overlay_notes["member_overlay"] += 1
            rec.setdefault("details", {}).setdefault("overlays", []).append({
                "kind": "member_overlay", "canonical": spec["canonical"], "members": spec["members"],
                "source": spec["source"],
                "rule": "family gets the member when the family snapshot ships the program (cards dir)"})
        # (c) alpine column for the curated 89: curated member names ∩ alpine snapshot names
        for brid, c in self.bridges.items():
            target = self.alias.get(brid, brid)
            rec = self.caps.get(target)
            if not rec:
                continue
            if any(m.get("landscape") == "curated" and m.get("family") == "alpine" for m in rec["members"]):
                continue
            eq_by_name = {}
            for m in (c.get("members") or []):
                if m.get("name"):
                    eq_by_name.setdefault(m["name"], m.get("equivalence") or "partial")
            names = []
            if c.get("canonical"):
                names.append(c["canonical"])
                eq_by_name.setdefault(c["canonical"], "full")
            names += [m.get("name") for m in (c.get("members") or []) if m.get("name")]
            progs = self._family_programs("alpine")
            hits = [n for n in dict.fromkeys(names) if n in progs]
            if not hits:
                self.overlay_notes["alpine_curated_without"] += 1
                continue
            tool = c["canonical"] if c.get("canonical") in hits else hits[0]
            status = "as_shipped" if tool == c.get("canonical") else "by_equivalent"
            rec["members"].append({
                "landscape": "curated", "family": "alpine", "tool": tool, "status": status,
                "equivalence": eq_by_name.get(tool, "full"), "frame": "alpine-derived",
                "curated_id": brid,
                "note": "alpine derived: curated member name present in the alpine snapshot (594 cards); "
                        "no alpine column in CAP-gaps"})
            self.overlay_notes["alpine_curated"] += 1
            lv = rec.setdefault("levels", {})
            if "alpine" not in lv:
                lv["alpine"] = {"level": "L1", "status": status}
                rec["level_census"] = self._census(lv)
            rec.setdefault("details", {}).setdefault("overlays", []).append({
                "kind": "alpine_curated", "tool": tool, "status": status, "curated_id": brid,
                "source": "curated bridge member names ∩ alpine snapshot program names"})
        self.overlay_notes["curated_fix"] = len(CURATED_FAMILY_FIX)

    def _dedupe_notes(self):
        for cid, note in DEDUPE_NOTES.items():
            rec = self.caps.get(cid)
            if not rec:
                continue
            rec["dedupe"] = note
            have = {a["id"] for a in rec.get("aliases", [])}
            for merged in note.get("merged", []):
                if merged not in have:
                    rec.setdefault("aliases", []).append({"id": merged, "reason": note["reason"]})

    # ---- packages (2-R73)
    def _build_packages(self):
        d = _load("CAPOP-managers.json")
        self.packages_family_manager = {}
        for m in d["managers"]:
            for h in m.get("hosts", []):
                if m.get("tier") == "high-level" and h not in self.packages_family_manager:
                    self.packages_family_manager[h] = m["id"]
        for m in d["managers"]:                     # low-level only families (none expected)
            for h in m.get("hosts", []):
                self.packages_family_manager.setdefault(h, m["id"])
        self.managers = {m["id"]: m for m in d["managers"]}
        self.packages_ops = {o["op"]: o for o in d["ops"]}
        cells_by_op = defaultdict(list)
        for c in d["cells"]:
            cells_by_op[c["op"]].append(c)
        for op, o in self.packages_ops.items():
            cid = o["capability"]
            rec = self._rec(cid)
            rec.update({"verb": o.get("verb"), "object": o.get("object"), "domain": "packages",
                        "definition": o.get("definition", ""), "status": "built"})
            rec["landscapes"].append("packages")
            cells = cells_by_op[op]
            privs, nets, cfgs = set(), set(), set()
            keys, files, env = set(), set(), set()
            for c in cells:
                for fam in c.get("hosts", []):
                    self.program_index[c.get("tool")].add(cid)
                    for f_ in (self.managers.get(c["manager"], {}).get("helpers") or []):
                        self.program_index[f_].add(cid)
                    privs.add(c.get("privilege"))
                    nets.add(bool(c.get("preconditions", {}).get("network")))
                    cfgs.add(bool(c.get("preconditions", {}).get("config")))
                    cfg = c.get("config") or {}
                    keys.update(cfg.get("keys") or [])
                    files.update(cfg.get("files") or [])
                    env.update(cfg.get("env") or [])
                    rec["members"].append({
                        "landscape": "packages", "family": fam, "manager": c["manager"], "cell_id": c["cell_id"],
                        "tool": c.get("tool"), "form": c.get("form"), "token": c.get("token"),
                        "kind": c.get("kind"), "status": c.get("status"), "confirm": c.get("confirm"),
                        "level": (c.get("level") or {}).get(fam), "privilege": c.get("privilege"),
                        "non_interactive": (c.get("non_interactive") or {}).get("form"),
                        "dry_run": (c.get("dry_run") or {}).get("form"),
                        "key_options": [k.get("form") for k in (c.get("key_options") or [])],
                        "note": c.get("note"),
                    })
                rec["equivalents"] = rec.get("equivalents") or {}
            rec["preconditions"] = {"present": any(c.get("status") in ("present", "partial") for c in cells),
                                    "privilege": "|".join(sorted(p for p in privs if p)) or None,
                                    "network": any(nets), "config": any(cfgs)}
            rec["effects"] = o.get("effects")
            rec["config_surface"] = {"keys": sorted(keys), "files": sorted(files), "env": sorted(env)}
            rec["details"]["packages"] = {
                "op": op, "cells": [_compact_pkg_cell(c) for c in cells],
                "managers": sorted({c["manager"] for c in cells}),
                "families": sorted({h for c in cells for h in c.get("hosts", [])}),
            }
            ev = []
            seen = set()
            for c in cells:
                for e in c.get("evidence") or []:
                    key = (e.get("kind"), e.get("file"))
                    if key in seen:
                        continue
                    seen.add(key)
                    ev.append({"kind": e.get("kind"), "file": e.get("file")})
            rec["evidence"].extend(ev[:14])
            rec["evidence"].append({"kind": "claims", "source": "capability-ops/2026-12-26"})
            rec["level_basis"] = "op-matrix cell level per host (protocol 34 §3)"
            rec["equivalents"] = self._equivalents_from_members(rec)
            self._finalize_levels(rec)

    # ---- system (2-R75)
    def _build_system(self):
        s = _load("CAPCENSUS-system.json")
        self.system = s
        groups = s["service_groups"]
        self.service_group_of_family = {}
        for g, v in groups.items():
            for f in v.get("families", []):
                self.service_group_of_family[f] = g
        self.knob_families = s["knob_families"]
        # service actions
        cells_by_action = defaultdict(list)
        for c in s["service_cells"]:
            cells_by_action[c["action"]].append(c)
        for a in s["service_actions"]:
            cid = a["capability"]
            rec = self._rec(cid)
            verb, obj = self._split_id(cid, object_first=True)
            rec.update({"verb": verb, "object": obj, "domain": "system", "definition": a["definition"],
                        "status": "built" if "built" not in rec["landscapes"] else rec["status"]})
            if "system" not in rec["landscapes"]:
                rec["landscapes"].append("system")
            if not rec["verb"]:
                rec["verb"], rec["object"] = verb, obj
            for c in cells_by_action[a["action"]]:
                g = c["group"]
                self.program_index[c.get("tool")].add(cid)
                for fam in groups[g]["families"]:
                    rec["members"].append({
                        "landscape": "system-service", "family": fam, "group": g, "cell_id": f"{g}:{a['action']}",
                        "tool": c.get("tool"), "form": c.get("form"), "token": c.get("token"),
                        "status": c.get("status"), "confirm": c.get("confirm"), "kind": c.get("kind"),
                        "note": c.get("note"), "evidence": (c.get("evidence") or [])[:3],
                    })
                for e in c.get("evidence") or []:
                    if {"kind": "docs", "file": e} not in rec["evidence"]:
                        rec["evidence"].append({"kind": "docs", "file": e})
            rec["details"]["system_service"] = {
                "action": a["action"],
                "cells": [{k: c.get(k) for k in ("action", "group", "families", "tool", "form", "token", "kind",
                                                   "status", "confirm", "note")} for c in cells_by_action[a["action"]]],
            }
            rec["evidence"].append({"kind": "claims", "source": "capability-census/2026-12-27"})
            rec["level_basis"] = "service cell status per init group (present/partial -> L1, absent -> L0; derived)"
            rec["equivalents"] = self._equivalents_from_members(rec)
            self._finalize_levels(rec, derive_l1=True)
        # knob ops
        kc_by_op = defaultdict(list)
        for c in s["knob_cells"]:
            kc_by_op[c["op"]].append(c)
        for o in s["knob_ops"]:
            cid = o["capability"]
            rec = self._rec(cid)
            verb, obj = self._split_id(cid, object_first=True)
            verb = {"enumerate": "list"}.get(verb, verb)
            if not rec.get("verb"):
                rec.update({"verb": verb, "object": obj})
            if not rec.get("domain"):
                rec["domain"] = "system"
            rec["definition"] = rec.get("definition") or o["definition"]
            if "system" not in rec["landscapes"]:
                rec["landscapes"].append("system")
            rec["status"] = rec.get("status") or "built"
            for c in kc_by_op[o["op"]]:
                self.program_index[c.get("tool")].add(cid)
                for fam in self.knob_families.get(c["family"], {}).get("families", []):
                    rec["members"].append({
                        "landscape": "system-knob", "family": fam, "knob_family": c["family"],
                        "cell_id": f"{c['family']}:{o['op']}", "tool": c.get("tool"), "form": c.get("form"),
                        "token": c.get("token"), "kind": c.get("kind"), "status": c.get("status"),
                        "level": c.get("level"), "confirm": c.get("confirm"), "note": c.get("note"),
                        "surface": c.get("surface"),
                    })
                for e in c.get("evidence") or []:
                    rec["evidence"].append({"kind": "docs", "file": e})
            rec["details"]["system_knob"] = {
                "op": o["op"],
                "cells": [{k: c.get(k) for k in ("op", "family", "families", "tool", "form", "token", "kind",
                                                   "status", "level", "confirm", "note", "surface")}
                          for c in kc_by_op[o["op"]]],
            }
            rec["evidence"].append({"kind": "claims", "source": "capability-census/2026-12-27"})
            rec["level_basis"] = "knob cell level per knob family (protocol 34 §3)"
            rec["equivalents"] = self._equivalents_from_members(rec)
            self._finalize_levels(rec)
        # correspondence candidates: alias_of -> alias; new -> candidate records
        classes = {}
        for d in s["domains"]:
            for c in d["classes"]:
                classes[c["class"]] = c
        self.system_candidates = s["candidates"]
        for cand in s["candidates"]:
            cid = cand["capability"]
            if cand.get("alias_of"):
                self.alias[cid] = cand["alias_of"]
                continue
            if cid in self.caps:
                rec = self.caps[cid]
                if "system" not in rec["landscapes"]:
                    rec["landscapes"].append("system")
                cls_ = classes.get((cand.get("classes") or [None])[0], {})
                forms = self._candidate_forms(cls_.get("class"), _tool_names(cls_))
                self.cand_forms[cid] = forms
                rec.setdefault("details", {}).setdefault("system_candidate", []).append({
                    "design": cand.get("design"), "class": (cand.get("classes") or [None])[0],
                    "status": cand.get("status"), "forms": forms,
                    "form_status": ("forms from SYSTEM-enumerators.json (protocol 33)"
                                    if forms else "unknown (no enumerator for the class)")})
                continue
            cls_ = classes.get((cand.get("classes") or [None])[0], {})
            rec = self._rec(cid)
            rec.update({"verb": None, "object": None, "domain": "system",
                        "definition": cls_.get("axis", ""), "status": "candidate:" + str(cand.get("design"))})
            rec["landscapes"].append("system")
            forms = self._candidate_forms(cls_.get("class"), _tool_names(cls_))
            self.cand_forms[cid] = forms
            rec["details"]["system_candidate"] = [{
                "design": cand.get("design"), "status": cand.get("status"),
                "class": cls_.get("class"), "group": cls_.get("group"), "axis": cls_.get("axis"),
                "delta": cls_.get("delta"), "enumerators": cls_.get("enumerators"),
                "families_evidenced": cls_.get("families_evidenced"),
                "level_by_group": cls_.get("level_by_group"), "tools": cls_.get("tools"),
                "evidence": cls_.get("evidence"),
                "forms": forms,
                "form_status": ("forms from SYSTEM-enumerators.json (protocol 33)"
                                if forms else "unknown (no enumerator for the class)"),
            }]
            for g, tools_ in (cls_.get("tools") or {}).items():
                for t_ in tools_:
                    self.program_index[t_].add(cid)
                for fam in groups.get(g, {}).get("families", []):
                    rec["members"].append({"landscape": "system-candidate", "family": fam, "group": g,
                                           "tools": tools_, "status": cand.get("design")})
            rec["evidence"].append({"kind": "correspondence", "class": cls_.get("class"),
                                    "source": "CAPCENSUS-system.json"})
            rec["level_basis"] = ("candidate: design status of the correspondence class "
                                  "(designed/partial/unknown); no level claimed")

    def _load_enumerators(self):
        if getattr(self, "_enumerators", None) is not None:
            return self._enumerators
        p = os.path.join(self.base, "SYSTEM-enumerators.json")
        en = []
        if os.path.exists(p):
            try:
                en = json.load(open(p)).get("enumerators") or []
            except Exception:
                en = []
        self._enumerators = en
        return en

    def _candidate_forms(self, cls_name, tools=None):
        """Concrete forms per family for a system correspondence class, from the protocol 33
        enumerator census (SYSTEM-enumerators.json: cmd + families + classes).  Ranked enumerable ->
        attributable -> observable -> derived, non-root before root, a class-known tool first, a
        single command before a compound one, then catalogue order."""
        out = defaultdict(list)
        if not cls_name:
            return {}
        toolset = set(tools or [])
        for idx_, e in enumerate(self._load_enumerators()):
            if e.get("primary_class") != cls_name and cls_name not in (e.get("classes") or []):
                continue
            cmd = e.get("cmd") or ""
            if not cmd:
                continue
            head = None
            for tok in cmd.split():
                if not tok.startswith("-") and not re.match(r"^[A-Z_]+=", tok):
                    head = os.path.basename(tok.rstrip(";"))
                    break
            for fam in e.get("families") or []:
                if fam in FAMILIES:
                    out[fam].append({"form": cmd, "enumerator": e.get("id"), "mode": e.get("mode"),
                                     "root": bool(e.get("root")), "man": e.get("man"),
                                     "package": e.get("package"), "order": idx_,
                                     "parts": cmd.count(";") + 1, "head": head,
                                     "tool": (head in toolset) if toolset else True,
                                     "primary": e.get("primary_class") == cls_name})
        rank = {"enumerable": 0, "attributable": 1, "observable": 2, "derived": 3, "absent": 4}
        for fam, rows in out.items():
            rows.sort(key=lambda r: (not r["primary"], rank.get(r.get("mode"), 5),
                                     r.get("root", False), not r.get("tool"), r["parts"],
                                     r["order"], r["form"]))
        return {f: rows[:4] for f, rows in out.items()}

    # ---- programs (2-R75)
    def _build_programs(self):
        p = _load("CAPCENSUS-programs.json")
        self.programs_census = p
        negatives = defaultdict(dict)
        for n in p.get("negatives_list", []):
            negatives[n["capability"]][n["family"]] = n.get("reason")
        merges = {}
        for m in (p.get("map89") or {}).get("merged_into", []):
            merges[m["capability"]] = m.get("merge")
        for c in p["classes"]:
            cid = c["capability"]
            rec = self._rec(cid)
            rec.update({"verb": c.get("verb"), "object": c.get("object"), "domain": "programs",
                        "definition": c.get("definition", ""), "status": "census"})
            if "programs" not in rec["landscapes"]:
                rec["landscapes"].append("programs")
            rec["details"]["programs"] = {
                "origin": c.get("origin"), "pairs": c.get("pairs"), "n_members": c.get("n_members"),
                "n_programs": c.get("n_programs"), "kinds": c.get("kinds"), "system": c.get("system"),
                "merge_note": merges.get(cid),
                "negatives": negatives.get(cid, {}),
            }
            rec["definition"] = rec["definition"] or c.get("definition", "")
            rec["evidence"].append({"kind": "census", "file": "CAPCENSUS-programs.json",
                                    "source": "capability-census/2026-12-27"})
            rec["level_basis"] = "programs census by_family level (L1/L2 from card records; L3 not evaluated)"
            self._absorb_census_members(rec, c, "programs")
            if merges.get(cid):
                rec["details"].setdefault("merge_note", merges[cid])

    # ---- development (2-R78)
    def _build_dev(self):
        d = _load("CAPCENSUS-dev.json")
        self.dev_census = d
        negatives = defaultdict(dict)
        for n in d.get("negatives_list", []):
            negatives[n["capability"]][n["family"]] = n.get("reason")
        for c in d["classes"]:
            cid = c["capability"]
            rec = self._rec(cid)
            fresh = "development" not in rec["landscapes"]
            if fresh:
                rec.update({"verb": c.get("verb"), "object": c.get("object"), "domain": "development",
                            "definition": c.get("definition", ""), "status": "census"})
                if "programs" not in rec["landscapes"]:
                    rec["domain"] = "development"
            rec["landscapes"].append("development") if "development" not in rec["landscapes"] else None
            rec["details"]["development"] = {
                "origin": c.get("origin"), "pairs": c.get("pairs"), "n_members": c.get("n_members"),
                "n_tools": c.get("n_tools"), "kinds": c.get("kinds"),
                "negatives": negatives.get(cid, {}), "note": c.get("note"),
            }
            if not rec.get("definition"):
                rec["definition"] = c.get("definition", "")
            rec["evidence"].append({"kind": "census", "file": "CAPCENSUS-dev.json",
                                    "source": "capability-census/2026-12-27b"})
            rec["level_basis"] = rec.get("level_basis") or \
                "development census by_family level (L1/L2 from card records; L3 not evaluated)"
            self._absorb_census_members(rec, c, "development")

    def _absorb_census_members(self, rec, c, landscape):
        by_family = c.get("by_family") or {}
        for m in c.get("members") or []:
            rec["members"].append({
                "landscape": landscape, "family": m.get("family"), "tool": m.get("program"),
                "program": m.get("program"), "dev_tool": m.get("tool"), "tokens": m.get("tokens") or [],
                "kinds": m.get("kinds") or [], "level": m.get("level"),
                "sub_options": m.get("sub_options", 0),
            })
            self.program_index[m.get("program")].add(rec["capability"])
            if m.get("tool"):
                self.program_index[m.get("tool")].add(rec["capability"])
        for fam, bf in by_family.items():
            if not bf or bf.get("members", 0) == 0:
                continue
            self.program_index  # (no-op, keep shape)
        # equivalents from levels (delta not recorded by the census)
        eq = {}
        negs = rec["details"].get(landscape, {}).get("negatives") or {}
        for fam in FAMILIES:
            bf = by_family.get(fam) or {}
            lvl = bf.get("level")
            if lvl in ("L1", "L2", "L3"):
                eq[fam] = {"equivalence": "full", "delta": None, "level": lvl,
                           "members": bf.get("members"), "basis": "census by_family level"}
            else:
                eq[fam] = {"equivalence": "no_equivalent", "delta": negs.get(fam),
                           "basis": "census negative" if fam in negs else "no census member"}
        if "equivalents" not in rec or not rec["equivalents"]:
            rec["equivalents"] = eq
        # levels
        lv = rec["levels"]
        for fam in FAMILIES:
            bf = by_family.get(fam) or {}
            lvl = bf.get("level") or ("L0" if fam in negs else None)
            if lvl:
                lv[fam] = {"level": lvl, "members": bf.get("members"),
                           "L1_cells": bf.get("L1"), "L2_cells": bf.get("L2")}
        rec["level_census"] = self._census(lv)
        # primary program (most families) for ranking
        prim = rec.get("primary_program")
        counts = Counter()
        for m in rec["members"]:
            if m.get("landscape") == landscape and m.get("tool"):
                counts[(m["tool"], m.get("family"))] = 1
        per = Counter()
        for (tool_, fam) in counts:
            per[tool_] += 1
        if per:
            best = sorted(per.items(), key=lambda kv: (-kv[1], len(kv[0]), kv[0]))[0]
            if not prim or best[1] > prim.get("families", 0):
                rec["primary_program"] = {"name": best[0], "families": best[1], "landscape": landscape}

    # ---- engine (2-R78)
    def _build_engine(self):
        e = _load("CAPCENSUS-engine.json")
        self.engine_census = e
        for v in e["verbs"]:
            cid = v["capability"]
            rec = self._rec(cid)
            rec.update({"verb": v.get("verb"), "object": v.get("object"), "domain": "engine",
                        "definition": v.get("definition", ""), "status": v.get("status")})
            if "engine" not in rec["landscapes"]:
                rec["landscapes"].append("engine")
            rec["preconditions"] = v.get("preconditions")
            rec["effects"] = v.get("effects")
            rec["config_surface"] = v.get("config")
            rec["engine_profiles"] = v.get("profiles") or {}
            rec["details"]["engine"] = {"plan_verb": v.get("plan_verb"), "implemented_in": v.get("implemented_in"),
                                        "evidence": v.get("evidence"), "profiles": v.get("profiles"),
                                        "claimable": v.get("claimable")}
            for ev in v.get("evidence") or []:
                rec["evidence"].append({"kind": "engine", "ref": ev})
            rec["evidence"].append({"kind": "claims", "source": "capability-census/2026-12-27b"})
            rec["level_basis"] = "engine profile levels (slim/standard/max, spec-tier-design)"
            rec["levels"] = {p: {"level": l, "profile": True} for p, l in (v.get("profiles") or {}).items()}
            rec["level_census"] = self._census(rec["levels"])

    # ---- level / equivalent helpers
    @staticmethod
    def _census(levels):
        out = {"L0": 0, "L1": 0, "L2": 0, "L3": 0}
        for v in levels.values():
            lvl = v.get("level") if isinstance(v, dict) else v
            if lvl in out:
                out[lvl] += 1
        return out

    def _finalize_levels(self, rec, derive_l1=False):
        lv = {}
        for m in rec["members"]:
            fam = m.get("family")
            if not fam:
                continue
            lvl = m.get("level")
            status = m.get("status")
            if not lvl and derive_l1 and status:
                lvl = "L0" if STATUS_RANK.get(status, 9) >= 3 else "L1"
            if not lvl:
                continue
            cur = lv.get(fam)
            if not cur or LEVEL_ORDER.get(lvl, -1) > LEVEL_ORDER.get(cur.get("level", "L0"), -1):
                lv[fam] = {"level": lvl, "status": status}
        if lv:
            rec["levels"] = lv
        rec["level_census"] = self._census(rec["levels"])

    @staticmethod
    def _equivalents_from_members(rec):
        out = {}
        for m in rec["members"]:
            fam = m.get("family")
            if not fam:
                continue
            status = m.get("status")
            eq = "full" if status in ("present", "as_shipped", "implemented") else \
                 ("partial" if status in ("partial", "unconfirmed", "by_equivalent") else "no_equivalent")
            cur = out.get(fam)
            if not cur or STATUS_RANK.get(status, 9) < STATUS_RANK.get(cur.get("_status"), 9):
                out[fam] = {"equivalence": eq, "_status": status, "delta": m.get("note"),
                            "basis": m.get("landscape")}
        for v in out.values():
            v.pop("_status", None)
        return out

    # ---- snapshots
    def _discover_snapshots(self):
        for kind, d in (("cards", self.cards_dir), ("cards-development", self.cards_dev_dir)):
            if not os.path.isdir(d):
                continue
            for name in sorted(os.listdir(d)):
                p = os.path.join(d, name)
                if not os.path.isdir(p) or name.startswith("_"):
                    continue
                for fam in FAMILIES:
                    if name.startswith(fam):
                        self._snap.setdefault((kind, fam), p)
                        break

    def card(self, kind, family, program):
        key = (kind, family, program)
        if key in self._card_cache:
            return self._card_cache[key]
        d = self._snap.get((kind, family))
        c = None
        if d:
            p = os.path.join(d, program, "card.json")
            if os.path.exists(p):
                try:
                    c = json.load(open(p))
                except Exception:
                    c = None
        self._card_cache[key] = c
        return c

    # ---- lexicon
    def _build_lexicon(self):
        self.docs, self.idf = {}, {}
        df = Counter()
        for cid, rec in self.caps.items():
            toks = set(tokens(rec.get("definition") or ""))
            toks |= set(tokens(cid.split(":", 1)[-1].replace("-", " ")))
            for nm in (rec.get("curated_names") or {}).values():
                toks |= set(tokens(nm))
            self.docs[cid] = toks
            df.update(toks)
        n = max(1, len(self.caps))
        for t, c in df.items():
            self.idf[t] = math.log(1.0 + n / (1.0 + c))
        self.idf_default = math.log(1.0 + n)
        # ---- 2-R80 paraphrase lexicon: token evidence per capability derived from the T7
        # intent_example claims (built by capability_lexicon.py).  A second idf-weighted document
        # per capability, scored exactly like the definition overlap.
        self.para_tokens, self.para_idf = {}, {}
        self.para_idf_sum = {}
        self.para_idf_default = self.idf_default
        self.lexicon = None
        self.lexicon_info = {"loaded": False}
        if self.use_lexicon and os.path.exists(LEXICON):
            try:
                lx = json.load(open(LEXICON))
            except Exception:
                lx = None
            if lx and lx.get("capabilities"):
                self.lexicon = lx
                pfc = Counter()
                for cid, v in lx["capabilities"].items():
                    if cid not in self.caps:
                        continue
                    toks = set((v.get("tokens") or {}).keys())
                    if not toks:
                        continue
                    self.para_tokens[cid] = toks
                    pfc.update(toks)
                pn = max(1, len(self.para_tokens))
                for t, c in pfc.items():
                    self.para_idf[t] = math.log(1.0 + pn / (1.0 + c))
                self.para_idf_default = math.log(1.0 + pn)
                self.para_idf_sum = {cid: sum(self.para_idf.get(t, self.para_idf_default) for t in toks)
                                     for cid, toks in self.para_tokens.items()}
                self.lexicon_info = {
                    "loaded": True, "file": "probes/runtime/capability_lexicon.json",
                    "capabilities": len(self.para_tokens),
                    "phrases": sum(v.get("n_phrases", 0) for v in lx["capabilities"].values()),
                    "claims": (lx.get("counts") or {}).get("claims"),
                    "round": lx.get("round"),
                }
        # programme name matcher: sort keys longest first for greedy match
        self._prog_names = sorted([p for p in self.program_index if p], key=lambda x: (-len(x), x))
        self._prog_re = {}
        for p in self._prog_names:
            esc = re.escape(p.lower())
            self._prog_re[p] = re.compile(r"(?<![a-z0-9_\-])" + esc + r"(?![a-z0-9_\-])")

    def _matches(self, text):
        qn = qnorm(text)
        qt = set(tokens(text))
        q_verbs, q_objs = set(), set()
        for v, forms in VERB_SYN.items():
            for f in forms:
                if (" " in f and (" " + f + " ") in qn) or (" " not in f and stem(f) in qt):
                    q_verbs.add(v)
                    break
        for o, forms in OBJ_SYN.items():
            for f in forms:
                if (" " in f and (" " + f + " ") in qn) or (" " not in f and stem(f) in qt):
                    q_objs.add(o)
                    break
        progs = [p for p in self._prog_names if self._prog_re[p].search(text.lower())]
        cues = []
        for cid, phrases in CUES.items():
            if cid not in self.caps and cid not in self.alias:
                continue
            for ph in phrases:
                if " " in ph or "." in ph or "/" in ph:
                    if (" " + ph + " ") in qn:
                        cues.append((cid, ph, 1.6 if " " in ph else 0.8))
                else:
                    toks = tokens(ph) or [ph]
                    if (" " + ph + " ") in qn or all(t in qt for t in toks):
                        cues.append((cid, ph, 0.4))
        return qn, qt, q_verbs, q_objs, progs, cues

    def _scores(self, text):
        qn, qt, q_verbs, q_objs, progs, cues = self._matches(text)
        low = text.lower()
        raw_words = re.findall(r"[a-z0-9][a-z0-9._-]*", low)
        first_word = raw_words[0] if raw_words else ""
        has_stop = any(w in STOP for w in re.findall(r"[a-z']+", low)[1:])
        flags = bool(re.search(r"(?<![\w])--?[a-z]", low))
        cue_score = defaultdict(float)
        cue_hits = defaultdict(list)
        for cid, ph, w in cues:
            tgt = self.alias.get(cid, cid)
            cue_score[tgt] += w
            cue_hits[tgt].append(ph)
        den = sum(self.idf.get(t, self.idf_default) for t in qt) or 1.0
        rows = []
        prog_toks = set()
        for p in progs:
            prog_toks |= {stem(x) for x in p.split("-") if x}
        for cid, rec in self.caps.items():
            s = 0.0
            verb = rec.get("verb")
            obj = rec.get("object")
            if verb and (verb in q_verbs or stem(verb) in qt):
                s += 1.0
            if obj and (obj in q_objs or stem(obj) in qt):
                s += 0.8
            inter = qt & self.docs[cid]
            if inter:
                s += 1.2 * min(1.0, sum(self.idf.get(t, self.idf_default) for t in inter) / den)
            para_hit = 0.0
            if self.para_tokens:
                pt = self.para_tokens.get(cid)
                if pt:
                    pinter = qt & pt
                    if pinter:
                        # cosine-like: idf mass of the intersection against both vectors, so a
                        # capability with a broad paraphrase doc does not win on common words
                        qsum = sum(self.para_idf.get(t, self.para_idf_default) for t in qt) or 1.0
                        dsum = self.para_idf_sum.get(cid) or 1.0
                        numer = sum(self.para_idf.get(t, self.para_idf_default) for t in pinter)
                        para_hit = round(1.4 * min(1.0, numer / math.sqrt(qsum * dsum)), 3)
                        s += para_hit
            cs = cue_score.get(cid, 0.0)
            if cs:
                s += min(2.4, cs)
            pb = 0.0
            if progs:
                mine = [p for p in progs if cid in self.program_index.get(p, ())]
                if mine:
                    mtoks = set()
                    for m in rec["members"]:
                        if m.get("tool") in mine or m.get("program") in mine:
                            mtoks |= {stem(x) for x in (m.get("tokens") or []) if x}
                            mtoks |= set(tokens(m.get("token") or ""))
                    tok_hit = bool(mtoks & (qt | prog_toks))
                    if first_word in mine and (not has_stop or flags):
                        pb = 1.4
                    elif tok_hit:
                        pb = 0.9
                    else:
                        pb = 0.3
                    if tok_hit and pb >= 1.4:
                        pb += 0.4
                    s += pb
            rows.append({"capability": cid, "score": round(s, 3),
                         "parts": {"verb": bool(verb and (verb in q_verbs or stem(verb) in qt)),
                                   "object": bool(obj and (obj in q_objs or stem(obj) in qt)),
                                   "overlap": round(len(inter) / max(1, len(qt)), 2) if qt else 0.0,
                                   "paraphrase": para_hit,
                                   "cues": cue_hits.get(cid, []), "program": pb}})
        rows.sort(key=lambda r: (-r["score"], r["capability"]))
        return rows, {"verbs": sorted(q_verbs), "objects": sorted(q_objs), "programs": progs,
                      "cues": sorted({c for c, _, _ in cues})}

    # ---- public: resolve
    def resolve_id(self, cid):
        cid = cid.strip()
        if not cid.startswith("capability:"):
            cid = "capability:" + cid
        if cid in self.caps:
            return cid, None
        if cid in self.alias:
            return self.alias[cid], cid
        low = cid.lower()
        for k in self.caps:
            if k.lower() == low:
                return k, None
        return None, None

    def resolve_vo(self, verb, obj):
        verb, obj = verb.strip().lower(), obj.strip().lower()
        exact = f"capability:{verb}-{obj}"
        if exact in self.caps:
            return exact
        hits = []
        for cid, rec in self.caps.items():
            v, o = (rec.get("verb") or ""), (rec.get("object") or "")
            if (verb == v or verb in (v or "").split("-")) and (obj == o or obj in OBJ_SYN.get(o, [])):
                hits.append(cid)
        if not hits:
            hits = [cid for cid, rec in self.caps.items()
                    if rec.get("verb") == verb and rec.get("object") == obj]
        return hits[0] if len(hits) == 1 else (hits[0] if hits else None)

    def lexical(self, text, top=3, threshold=None):
        threshold = MIN_SCORE if threshold is None else threshold
        rows, parsed = self._scores(text)
        results = rows[:top] if top else rows
        best = results[0] if results else None
        abstain = (not best) or best["score"] < threshold
        return {"query": text, "parsed": parsed, "abstained": bool(abstain),
                "reason": ("below threshold %.2f (best %.2f)" % (threshold, best["score"])) if abstain and best
                else ("no candidate" if abstain else None),
                "threshold": threshold, "results": results if not abstain else rows[:top],
                "also_considered": rows[1:top] if not abstain else rows[:top]}

    def resolve(self, text, family=None, top=3):
        """Resolve an id, a verb×object pair, or free text.  Returns a dict with records."""
        t = (text or "").strip()
        out = {"query": t, "kind": None, "resolved": None, "requested": None, "results": []}
        if not t:
            out.update({"kind": "empty", "abstained": True, "reason": "empty query", "results": []})
            return out
        if t.lower().startswith("capability:") or t.lower().startswith("capability "):
            cid = t.replace(" ", "") if " " in t else t
            target, requested = self.resolve_id(cid)
            out["kind"] = "capability_id"
            if not target:
                out.update({"abstained": True, "reason": "unknown capability id", "results": []})
                return out
            out["resolved"] = target
            out["requested"] = requested or t
            out["results"] = [{"capability": target, "score": 1.0, "how_matched": "id"
                               + (" (alias of %s)" % requested if requested else "")}]
            out["abstained"] = False
            return out
        parts = t.split()
        if len(parts) == 2 and parts[0].lower() in {v for v in VERB_SYN}:
            cid = self.resolve_vo(parts[0], parts[1])
            if cid:
                out["kind"] = "verb_object"
                out["resolved"] = cid
                out["results"] = [{"capability": cid, "score": 1.0, "how_matched": "verb x object"}]
                out["abstained"] = False
                return out
        lex = self.lexical(t, top=top)
        out["kind"] = "intent"
        out.update({"abstained": lex["abstained"], "reason": lex.get("reason"), "parsed": lex["parsed"]})
        out["results"] = [{"capability": r["capability"], "score": r["score"], "how_matched": r["parts"]}
                          for r in lex["results"]]
        if not lex["abstained"]:
            out["resolved"] = lex["results"][0]["capability"]
        return out

    # ---- record rendering
    def record(self, cid, family=None, max_members=25):
        target, requested = self.resolve_id(cid)
        if not target:
            return None
        rec = json.loads(json.dumps(self.caps[target]))        # detach
        rec["requested"] = requested or cid
        members = rec.get("members") or []
        if family:
            members = [m for m in members if m.get("family") == family]
        by_family = defaultdict(list)
        for m in members:
            by_family[m.get("family")].append(m)
        rec["by_family"] = {}
        for fam in sorted(by_family, key=lambda f: FAMILIES.index(f) if f in FAMILIES else 99):
            ranked = self._rank_members(by_family[fam], rec)
            seen_t, deduped = set(), []
            for m in ranked:
                t = (m.get("tool") or m.get("program") or "").lower()
                if t and t in seen_t:
                    continue
                seen_t.add(t)
                deduped.append(m)
            rec["by_family"][fam] = {
                "n": len(deduped),
                "n_records": len(by_family[fam]),
                "members": [_member_view(m) for m in deduped[:max_members]],
                "truncated": len(deduped) > max_members,
            }
        rec["member_count"] = len(members)
        rec.pop("members", None)
        rec["level_census"] = rec.get("level_census") or self._census(rec.get("levels") or {})
        return rec

    def _rank_members(self, members, rec):
        verb = (rec.get("verb") or "").lower()
        prim = None
        for key in ("curated_canonical",):
            for v in (rec.get(key) or {}).values():
                prim = v
                break
        if not prim and rec.get("primary_program"):
            prim = rec["primary_program"]["name"]

        def key(m):
            tool = (m.get("tool") or m.get("program") or "").lower()
            toks = m.get("tokens") or []
            kinds = m.get("kinds") or []
            tier = 0
            if m.get("landscape") == "packages" and m.get("manager") in getattr(self, "managers", {}):
                tier = 0 if self.managers[m["manager"]].get("tier") == "high-level" else 1
            return (
                tier,
                0 if prim and tool == prim.lower() else 1,
                0 if (toks or "subcommand" in kinds or "flag" in kinds) else 1,
                0 if STATUS_RANK.get(m.get("status"), 1) <= 1 else 1,
                -LEVEL_ORDER.get(m.get("level") or "L0", -1),
                -(m.get("sub_options") or 0),
                len(tool),
                tool,
            )
        return sorted(members, key=key)

    # ---- public: how
    def how(self, cid, family=None, hint=None, max_impls=4):
        target, requested = self.resolve_id(cid)
        if not target:
            return None
        rec = self.caps[target]
        lands = rec["landscapes"]
        per_family = defaultdict(list)
        basis = []
        if "packages" in lands and "packages" in rec.get("details", {}):
            basis.append("packages op matrix (2-R73, CAPOP-managers.json)")
            for impl in self._how_packages(rec):
                for fam in impl["families"]:
                    per_family[fam].append(impl)
        if "system" in lands:
            if rec.get("details", {}).get("system_service"):
                basis.append("system service action matrix (2-R75, CAPCENSUS-system.json)")
                for impl in self._how_service(rec):
                    for fam in impl["families"]:
                        per_family[fam].append(impl)
            if rec.get("details", {}).get("system_knob"):
                basis.append("system knob operation matrix (2-R75, CAPCENSUS-system.json)")
                for impl in self._how_knob(rec, hint):
                    for fam in impl["families"]:
                        per_family[fam].append(impl)
            if rec.get("details", {}).get("system_candidate"):
                sc = self._how_candidate(rec)
                if sc:
                    basis.append("system enumerators for the correspondence class "
                                 "(2-R64 SYSTEM-enumerators.json, protocol 33)")
                for impl in sc:
                    for fam in impl["families"]:
                        per_family[fam].append(impl)
        if "programs" in lands and (rec.get("details", {}).get("programs")):
            basis.append("programs census members (2-R75) + card options (schema v1.2)")
            for impl in self._how_census(rec, "programs", hint):
                per_family[impl["family"]].append(impl)
        if "development" in lands and (rec.get("details", {}).get("development")):
            basis.append("development census members (2-R78) + card options (schema v1.2)")
            for impl in self._how_census(rec, "development", hint):
                per_family[impl["family"]].append(impl)
        if "engine" in lands:
            basis.append("engine census records (2-R78, CAPCENSUS-engine.json)")
            d = rec.get("details", {}).get("engine") or {}
            impl = {"landscape": "engine", "families": ["engine"], "tool": "claims/cli.py",
                    "form": (d.get("implemented_in") or ["-"])[0], "status": rec.get("status"),
                    "implemented_in": d.get("implemented_in"), "evidence": d.get("evidence"),
                    "profiles": rec.get("engine_profiles")}
            per_family["engine"].append(impl)
        if "curated" in lands:
            # 2-R80: curated members are added even when the record also has matrix or census
            # implementations; _impl_key ranks a matrix / canonical implementation first
            if not any("curated 89" in b for b in basis):
                basis.append("curated 89 per-family member records (protocol 31)")
            for impl in self._how_curated(rec):
                per_family[impl["family"]].append(impl)

        out = {"capability": target, "requested": requested or cid, "definition": rec.get("definition"),
               "family": family, "basis": basis, "top": None, "by_family": {}}
        for fam, impls in per_family.items():
            ranked = sorted(impls, key=lambda x: self._impl_key(x, hint))
            out["by_family"][fam] = ranked[:max_impls]
        if family:
            fam = "engine" if family == "engine" else family
            impls = out["by_family"].get(fam, [])
            out["top"] = impls[0] if impls else None
            out["alternatives"] = impls[1:]
            out["available"] = bool(impls)
        else:
            first = None
            for fam in FAMILIES + ["engine"]:
                if out["by_family"].get(fam):
                    first = {fam: out["by_family"][fam][0]}
                    break
            out["top_by_family"] = {fam: impls[0] for fam, impls in out["by_family"].items()}
            out["top"] = first
        return out

    @staticmethod
    def _impl_key(impl, hint):
        status = impl.get("status") or ""
        hint_toks = set(tokens(hint or ""))
        name = (impl.get("knob_family") or impl.get("tool") or "").lower()
        n_toks = set(stem(t) for t in name.replace("-", " ").split() if t)
        hint_match = 0 if (hint_toks and (n_toks & hint_toks)) else 1
        land = impl.get("landscape")
        cm = impl.get("canonical_match")
        # 2-R80: the leading element is the implementation class so keys from different layers are
        # comparable: matrix / canonical-curated 0, census canonical 1, census member 2, curated
        # record 3, candidate-derived enumerator 4.
        if land == "system-service":
            return (0, STATUS_RANK.get(status, 1), name)
        if land in ("system-knob", "packages"):
            order = KNOB_ORDER.get(impl.get("knob_family"), 9)
            return (0, hint_match, STATUS_RANK.get(status, 1),
                    -LEVEL_ORDER.get(impl.get("level") or "L0", -1), order, name)
        if land in ("programs", "development"):
            return (0 if cm == "curated" else (1 if cm else 2), hint_match, name)
        if land == "curated":
            return (3, hint_match, name)
        if land == "system-candidate":
            mode = {"enumerable": 0, "attributable": 1, "observable": 2, "derived": 3}.get(impl.get("mode"), 4)
            return (4, 0 if impl.get("form") else 1, mode, 1 if impl.get("root") else 0,
                    impl.get("rank") or 0, hint_match, name)
        return (0, 0, name)

    # ---- how helpers
    def _how_packages(self, rec):
        d = rec["details"]["packages"]
        cells = d["cells"]
        out = []
        for c in cells:
            for fam in c.get("hosts", []):
                impl = {"landscape": "packages", "families": [fam], "manager": c.get("manager"),
                        "family": fam, "tool": c.get("tool"), "form": c.get("form"),
                        "status": c.get("status"), "confirm": c.get("confirm"), "level": c.get("level", {}).get(fam),
                        "privilege": c.get("privilege"), "key_options": c.get("key_options"),
                        "non_interactive": c.get("non_interactive"), "dry_run": c.get("dry_run"),
                        "config": c.get("config"), "note": c.get("note"), "cell_id": c.get("cell_id"),
                        "evidence": c.get("evidence")}
                ni = (c.get("non_interactive") or {}).get("form")
                dr = (c.get("dry_run") or {}).get("form")
                impl["template"] = _template(c.get("form"), ni)
                impl["template_dry_run"] = _template(c.get("form"), dr)
                out.append(impl)
        return out

    def _how_service(self, rec):
        out = []
        for c in rec["details"]["system_service"]["cells"]:
            if not c.get("form"):
                out.append({"landscape": "system-service", "families": c.get("families") or [],
                            "tool": c.get("tool"), "form": None, "status": c.get("status"),
                            "note": c.get("note"), "group": c.get("group")})
                continue
            out.append({"landscape": "system-service", "families": c.get("families") or [], "group": c.get("group"),
                        "tool": c.get("tool"), "form": c.get("form"), "token": c.get("token"),
                        "kind": c.get("kind"), "status": c.get("status"), "confirm": c.get("confirm"),
                        "template": c.get("form"), "note": c.get("note")})
        return out

    def _how_candidate(self, rec):
        """Per-family forms of a system correspondence candidate from the protocol 33 enumerator
        census; families with no enumerator are marked unknown, not silently dropped."""
        cid = rec["capability"]
        forms = self.cand_forms.get(cid) or {}
        det = (rec.get("details", {}).get("system_candidate") or [{}])[0]
        fams = {m.get("family") for m in rec["members"]
                if m.get("landscape") == "system-candidate" and m.get("family")}
        for f in (det.get("families_evidenced") or []):
            if f in FAMILIES:
                fams.add(f)
        out = []
        for fam in sorted(fams, key=lambda f: FAMILIES.index(f) if f in FAMILIES else 99):
            rows = forms.get(fam) or []
            if not rows:
                out.append({"landscape": "system-candidate", "families": [fam], "tool": None, "form": None,
                            "template": None, "status": "unknown", "mode": None, "root": None,
                            "note": "no enumerator for this family in SYSTEM-enumerators.json"})
                continue
            for i, r in enumerate(rows[:2]):
                cmd = r["form"]
                tool = os.path.basename(cmd.split()[0].rstrip(";")) if cmd.split() else None
                out.append({"landscape": "system-candidate", "families": [fam], "tool": tool, "form": cmd,
                            "template": cmd, "status": "candidate:" + str(det.get("design")),
                            "mode": r.get("mode"), "root": r.get("root"), "rank": i,
                            "enumerator": r.get("enumerator"), "man": r.get("man"), "note": None})
        return out

    def _how_knob(self, rec, hint):
        out = []
        for c in rec["details"]["system_knob"]["cells"]:
            fams = self.knob_families.get(c["family"], {}).get("families", [])
            impl = {"landscape": "system-knob", "families": fams, "knob_family": c.get("family"),
                    "tool": c.get("tool"), "form": c.get("form"), "status": c.get("status"),
                    "level": c.get("level"), "token": c.get("token"), "kind": c.get("kind"),
                    "confirm": c.get("confirm"), "note": c.get("note"), "surface": c.get("surface"),
                    "template": c.get("form")}
            out.append(impl)
        return out

    def _how_census(self, rec, landscape, hint):
        hint_toks = set(tokens(hint or "")) | {stem(rec.get("verb") or ""), stem(rec.get("object") or "")}
        out = []
        target_toks = set(tokens(rec.get("definition") or "")) | hint_toks
        for fam in FAMILIES:
            mems = [m for m in rec["members"] if m.get("landscape") == landscape and m.get("family") == fam]
            if not mems:
                continue
            ranked = self._rank_members(mems, rec)
            seen = set()
            # the curated canonical implementation (protocol 31) is the named member of the capability;
            # surface it first when the curated record knows the member on this family
            canon = self._curated_member(rec, fam, hint)
            canon_tool = (canon or {}).get("tool")
            if canon and canon_tool:
                tool = canon_tool
                seen.add(tool)
                card = self.card("cards-development" if landscape == "development" else "cards", fam, tool)
                opts, sub = _card_options(card, [], target_toks)
                out.append({"landscape": landscape, "family": fam, "tool": tool, "program": tool,
                            "tokens": [], "form": tool, "template": tool + " [options]", "status": canon.get("status"),
                            "level": "L1" if canon.get("status") in ("as_shipped", "by_equivalent") else "L0",
                            "kinds": ["curated"], "canonical_match": "curated", "candidate_options": opts,
                            "subcommand": sub, "curated_id": canon.get("curated_id"),
                            "equivalence": canon.get("equivalence")})
            for m in ranked[:8]:
                tool = m.get("dev_tool") if landscape == "development" else m.get("tool")
                tool = tool or m.get("tool")
                if tool in seen:
                    continue
                seen.add(tool)
                card_prog = tool
                card = self.card("cards-development" if landscape == "development" else "cards", fam, card_prog)
                toks = [t for t in dict.fromkeys(m.get("tokens") or []) if t]
                form = tool + (" " + toks[0] if toks else "")
                opts, sub = _card_options(card, toks, target_toks)
                impl = {"landscape": landscape, "family": fam, "tool": tool, "program": m.get("program"),
                        "tokens": toks, "form": form, "template": form + " [options]",
                        "status": "member", "level": m.get("level"), "kinds": m.get("kinds"),
                        "sub_options": m.get("sub_options"),
                        "canonical_match": self._is_primary(rec, tool), "candidate_options": opts,
                        "subcommand": sub}
                out.append(impl)
        return out

    def _curated_member(self, rec, fam, hint=None):
        """The curated member of the capability on `fam`, hint-aware: among the curated ids the
        capability subsumes (e.g. hash-md5 / hash-sha256), a query that names one of them
        (sha256, md5) selects it; a family outside the 8-family curated baseline nominates the
        canonical program as a gap."""
        ms = [m for m in rec["members"] if m.get("landscape") == "curated" and m.get("family") == fam]
        cands = []
        for m in ms:
            cid = m.get("curated_id")
            tool = m.get("tool")
            if not tool and m.get("status") == "gap":
                tool = (rec.get("curated_canonical") or {}).get(cid)
            if tool:
                cands.append((dict(m), tool))
        if not cands:
            for cid, canon in (rec.get("curated_canonical") or {}).items():
                if canon:
                    cands.append(({"curated_id": cid, "status": "gap", "family": fam, "tool": None,
                                   "equivalence": None,
                                   "note": "family outside the curated 8-family baseline"}, canon))
        if not cands:
            return None
        ht = set(tokens(hint or ""))
        hy = {(rec.get("verb") or ""), (rec.get("object") or "")}
        hy = {stem(x) for x in hy if x}

        def key(c):
            m, tool = c
            cid = m.get("curated_id") or ""
            name_t = set(tokens(cid.replace("-", " "))) | set(tokens(self.curated_names.get(cid, ""))) | \
                set(tokens(tool))
            match = 0 if (ht and ht & (name_t - hy)) else 1
            return (match, STATUS_RANK.get(m.get("status"), 9), tool)
        cands.sort(key=key)
        m, tool = cands[0]
        m["tool"] = tool
        return m

    def _is_primary(self, rec, tool):
        for v in (rec.get("curated_canonical") or {}).values():
            if v and tool and v.lower() == tool.lower():
                return "primary"
        pp = rec.get("primary_program")
        if pp and pp.get("name") and tool and pp["name"].lower() == tool.lower():
            return "primary"
        return None

    def _how_curated(self, rec):
        out = []
        by_fam = defaultdict(list)
        for m in rec["members"]:
            if m.get("landscape") == "curated" and m.get("family"):
                by_fam[m["family"]].append(m)
        for fam, ms in by_fam.items():
            for m in ms:
                out.append({"landscape": "curated", "families": [fam], "family": fam, "tool": m.get("tool"),
                            "form": m.get("tool"), "status": m.get("status"), "level": "L0"
                            if m.get("status") == "no_equivalent" else "L1",
                            "equivalence": m.get("equivalence"), "curated_id": m.get("curated_id"),
                            "note": "curated equivalence record; no op-matrix form"})
        return out

    # ---- public: levels
    def levels(self, cid):
        target, requested = self.resolve_id(cid)
        if not target:
            return None
        rec = self.caps[target]
        out = {"capability": target, "requested": requested or cid, "definition": rec.get("definition"),
               "domain": rec.get("domain"), "landscapes": rec["landscapes"],
               "levels": rec.get("levels") or {}, "census": rec.get("level_census") or self._census(rec.get("levels") or {}),
               "basis": rec.get("level_basis"), "equivalents": rec.get("equivalents")}
        d = rec.get("details", {})
        if "programs" in d or "development" in d:
            for land in ("programs", "development"):
                if land in d:
                    out[land + "_by_family"] = {
                        fam: {"level": (bf or {}).get("level"), "members": (bf or {}).get("members")}
                        for fam, bf in (self._by_family(rec, land)).items()}
        if rec.get("engine_profiles"):
            out["profiles"] = rec["engine_profiles"]
        if "system" in rec["landscapes"] and d.get("system_candidate"):
            out["candidate"] = d["system_candidate"]
        return out

    def _by_family(self, rec, land):
        # the census stores by_family per landscape; rebuild from details (only levels + counts needed)
        out = {}
        for m in rec["members"]:
            if m.get("landscape") != land:
                continue
            fam = m.get("family")
            out.setdefault(fam, {"level": None, "members": 0,
                                 "L1": 0, "L2": 0})
            out[fam]["members"] += 1
            lvl = m.get("level") or "L0"
            out[fam]["level"] = max(out[fam]["level"] or "L0", lvl, key=lambda x: LEVEL_ORDER.get(x, 0))
            if lvl in ("L1", "L2"):
                out[fam][lvl] += 1
        return out

    # ---- public: list
    def list_landscape(self, landscape=None, limit=None):
        rows = []
        for cid in self.order:
            rec = self.caps[cid]
            if landscape and landscape != "all" and landscape not in rec["landscapes"]:
                continue
            rows.append({
                "capability": cid, "verb": rec.get("verb"), "object": rec.get("object"),
                "domain": rec.get("domain"), "landscapes": rec["landscapes"], "status": rec.get("status"),
                "definition": rec.get("definition"), "members": sum(1 for _ in rec["members"]),
                "families": len([f for f in (rec.get("levels") or {}) if f in FAMILIES]),
                "level_census": rec.get("level_census") or self._census(rec.get("levels") or {}),
                "aliases": [a["id"] for a in rec.get("aliases", [])],
            })
        if limit:
            rows = rows[:limit]
        return rows

    def summary(self):
        by_land = Counter()
        for cid, rec in self.caps.items():
            for l in rec["landscapes"]:
                by_land[l] += 1
        alias_ids = set(self.alias) | {a["id"] for r in self.caps.values() for a in r.get("aliases", [])}
        out = {"capabilities": len(self.caps), "by_landscape": dict(by_land),
               "with_members": sum(1 for r in self.caps.values() if r["members"]),
               "members_total": sum(len(r["members"]) for r in self.caps.values()),
               "aliases": len(alias_ids),
               "aliases_in_map": len(self.alias),
               "deduped": {cid: r["dedupe"]["merged"] or [cid] for cid, r in self.caps.items() if r.get("dedupe")},
               "overlays": getattr(self, "overlay_notes", {}),
               "lexicon": getattr(self, "lexicon_info", {"loaded": False}),
               "build_seconds": getattr(self, "build_seconds", None)}
        return out


# --------------------------------------------------------------------------- helpers


def _tool_names(cls_):
    """Flat tool-name list of a system correspondence class (tools is {init-group: [names]})."""
    return [t for ts in ((cls_ or {}).get("tools") or {}).values() for t in ts]


def _compact_pkg_cell(c):
    return {k: c.get(k) for k in ("cell_id", "manager", "hosts", "tool", "form", "token", "kind", "status",
                                  "confirm", "level", "privilege", "non_interactive", "dry_run", "key_options",
                                  "config", "note")}


def _template(form, flag):
    """Concrete invocation template: insert a flag before the first placeholder
    (apt-get install <pkg> + --yes -> apt-get install --yes <pkg>)."""
    if not form:
        return None
    if not flag:
        return form
    idx = form.find("<")
    if idx == -1:
        return form + " " + flag
    return (form[:idx].rstrip() + " " + flag + " " + form[idx:]).strip()


def _member_view(m):
    keep = {k: v for k, v in m.items() if v not in (None, [], {}, "") and k not in ("evidence", "surface")}
    return keep


def _card_options(card, toks, target_toks, max_opts=5):
    """Return (options, subcommand) from a card v1.2: the subcommand matching one of the member
    tokens if present, else the top-level options; ranked by label overlap with the target."""
    if not card:
        return [], None
    subs = ((card.get("subcommands") or {}).get("value") or [])
    sub = None
    pool = []
    if toks:
        for s in subs:
            if (s.get("name") or "") in toks:
                sub = s.get("name")
                pool = s.get("options") or []
                break
    if not pool:
        pool = (card.get("options") or {}).get("value") or []
    scored = []
    for i, o in enumerate(pool):
        lab = o.get("label") or ""
        lt = set(tokens(lab.replace("-", " ")))
        ov = len(lt & target_toks)
        forms = [f.get("form") for f in (o.get("forms") or []) if f.get("form")]
        scored.append((-ov, i, {"form": forms[0] if forms else lab, "label": lab,
                                "description": (o.get("description") or "")[:110]}))
    scored.sort(key=lambda x: (x[0], x[1]))
    return [s[2] for s in scored[:max_opts]], sub


# --------------------------------------------------------------------------- CLI


def _print_resolve(idx, res, family, as_json):
    if as_json:
        out = dict(res)
        if res.get("resolved"):
            out["record"] = idx.record(res["resolved"], family=family)
        print(json.dumps(out, indent=1))
        return
    if res.get("abstained"):
        print(f"ABSTAIN  {res['query']!r}: {res.get('reason')}")
        return
    print(f"resolved: {res['resolved']}   ({res['kind']}, score {res['results'][0]['score']})")
    rec = idx.record(res["resolved"], family=family, max_members=8)
    print(f"  verb x object: {rec.get('verb')} x {rec.get('object')}   domain: {rec.get('domain')}  "
          f"landscapes: {','.join(rec.get('landscapes') or [])}")
    print(f"  definition: {rec.get('definition')}")
    lv = rec.get("levels") or {}
    if lv:
        print("  levels: " + "  ".join(f"{f}={v.get('level') if isinstance(v, dict) else v}" for f, v in lv.items()))
    for fam, bf in (rec.get("by_family") or {}).items():
        if family and fam != family:
            continue
        names = ", ".join(str(m.get("tool") or m.get("program")) for m in bf["members"][:6])
        print(f"  {fam}: {bf['n']} member(s){' (top: ' + names + ')' if names else ''}")
    if rec.get("preconditions"):
        print(f"  preconditions: {rec['preconditions']}")
    if rec.get("evidence"):
        print(f"  evidence: {len(rec['evidence'])} ref(s); first: {rec['evidence'][0]}")
    others = res.get("results", [])[1:]
    if others:
        print("  other candidates: " + ", ".join(f"{o['capability']} ({o['score']})" for o in others))


def _print_how(out, as_json, family):
    if as_json:
        print(json.dumps(out, indent=1))
        return
    if out is None:
        print("unknown capability")
        return
    print(f"how {out['capability']}  --  {out.get('definition')}")
    print("  basis: " + "; ".join(out.get("basis") or []))
    fams = [family] if family else [f for f in FAMILIES + ["engine"] if out["by_family"].get(f)]
    for fam in fams:
        impls = out["by_family"].get(fam) or []
        if not impls:
            print(f"  {fam}: no implementation recorded")
            continue
        for i, im in enumerate(impls):
            tag = "top" if i == 0 else "alt"
            if not (im.get("template") or im.get("form")):
                print(f"  {fam} [{tag}] no implementation (status: {im.get('status')})")
                continue
            templ = im.get("template") or im.get("form") or "-"
            extra = []
            if im.get("non_interactive"):
                extra.append("non-interactive: " + str(im["non_interactive"]))
            if im.get("dry_run"):
                extra.append("dry-run: " + str(im["dry_run"]))
            if im.get("privilege"):
                extra.append("privilege: " + str(im["privilege"]))
            if im.get("status"):
                extra.append("status: " + str(im["status"]))
            if im.get("level"):
                extra.append("level: " + str(im["level"]))
            if im.get("candidate_options"):
                extra.append("options: " + ", ".join(o["form"] for o in im["candidate_options"][:3]))
            if im.get("subcommand"):
                extra.append("subcommand: " + str(im["subcommand"]))
            print(f"  {fam} [{tag}] {templ}" + ("   (" + "; ".join(extra) + ")" if extra else ""))
    if out.get("top_by_family") and not family:
        pass


def _print_levels(out, as_json):
    if as_json:
        print(json.dumps(out, indent=1))
        return
    if out is None:
        print("unknown capability")
        return
    print(f"levels {out['capability']}  --  {out.get('definition')}")
    print(f"  basis: {out.get('basis')}")
    lv = out.get("levels") or {}
    fams = [f for f in FAMILIES if f in lv] + [f for f in lv if f not in FAMILIES]
    if fams:
        print("  " + "  ".join(f"{f}={lv[f].get('level') if isinstance(lv[f], dict) else lv[f]}" for f in fams))
    print("  census: " + "  ".join(f"{k}={v}" for k, v in (out.get("census") or {}).items()))
    if out.get("profiles"):
        print("  profiles: " + "  ".join(f"{k}={v}" for k, v in out["profiles"].items()))
    l0 = [f for f in fams if isinstance(lv[f], dict) and lv[f].get("level") == "L0"]
    if l0:
        print("  L0 (no implementation): " + ", ".join(l0))


def _print_list(rows, as_json):
    if as_json:
        print(json.dumps(rows, indent=1))
        return
    print(f"{'capability':46s} {'verb':16s} {'object':18s} {'mem':>5s} {'fam':>3s}  levels L0/L1/L2/L3")
    for r in rows:
        c = r["level_census"]
        print(f"{r['capability']:46s} {str(r['verb'] or '-'):16s} {str(r['object'] or '-'):18s} "
              f"{r['members']:5d} {r['families']:3d}  {c['L0']}/{c['L1']}/{c['L2']}/{c['L3']}")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("resolve", help="resolve id | verb object | free text to capability record(s)")
    r.add_argument("args", nargs="+")
    r.add_argument("--family", default=None)
    r.add_argument("--top", type=int, default=3)
    r.add_argument("--json", action="store_true")
    i = sub.add_parser("intent", help="lexical resolution of a natural-language intent")
    i.add_argument("text")
    i.add_argument("--top", type=int, default=3)
    i.add_argument("--json", action="store_true")
    h = sub.add_parser("how", help="invocation template per family")
    h.add_argument("capability")
    h.add_argument("--family", default=None)
    h.add_argument("--json", action="store_true")
    lv = sub.add_parser("levels", help="level census of a capability")
    lv.add_argument("capability")
    lv.add_argument("--json", action="store_true")
    l = sub.add_parser("list", help="list a landscape")
    l.add_argument("--landscape", default=None,
                   choices=LANDSCAPES + ["all"])
    l.add_argument("--limit", type=int, default=None)
    l.add_argument("--json", action="store_true")
    e = sub.add_parser("eval", help="run the intent evaluation set")
    e.add_argument("--write", action="store_true")
    e.add_argument("--json", action="store_true")
    a = ap.parse_args(argv)

    if a.cmd == "eval":
        import capability_eval
        res = capability_eval.run(write=a.write)
        print(json.dumps(res["summary"], indent=1) if a.json else capability_eval.text_report(res))
        return 0

    idx = CapabilityIndex()
    if a.cmd == "resolve":
        text = " ".join(a.args)
        if len(a.args) == 2 and not text.startswith("capability:"):
            # try verb object first; fall back to text
            res = idx.resolve(text, family=a.family, top=a.top)
        else:
            res = idx.resolve(text, family=a.family, top=a.top)
        _print_resolve(idx, res, a.family, a.json)
        return 0
    if a.cmd == "intent":
        res = idx.resolve(a.text, top=a.top)
        _print_resolve(idx, res, None, a.json)
        return 0
    if a.cmd == "how":
        target, _ = idx.resolve_id(a.capability)
        if not target:
            res = idx.resolve(a.capability, top=1)
            target = res.get("resolved")
        out = idx.how(target, family=a.family, hint=a.capability) if target else None
        _print_how(out, a.json, a.family)
        return 0
    if a.cmd == "levels":
        target, _ = idx.resolve_id(a.capability)
        if not target:
            res = idx.resolve(a.capability, top=1)
            target = res.get("resolved")
        _print_levels(idx.levels(target) if target else None, a.json)
        return 0
    if a.cmd == "list":
        rows = idx.list_landscape(a.landscape, limit=a.limit)
        _print_list(rows, a.json)
        if not a.json:
            print(f"-- {len(rows)} capability record(s)"
                  + (f" in landscape {a.landscape}" if a.landscape else "")
                  + f" (index: {idx.summary()})")
        return 0
    return 1


if __name__ == "__main__":
    sys.exit(main())
