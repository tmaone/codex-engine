#!/usr/bin/env python3
"""probes/capabilities/capcensus_src.py — the curated (T5) candidate source for the capability
census of 2-R75 (protocol 34 §4.2 step 1: candidates are curated, evidence confirms them).

Contents
  VERBS / OBJECTS     the verb and object lexicons used to read a verb x object out of a card
                      synopsis (NAME line) or a sub-command short (protocol 34 §4.1, programs row)
  CLASSES             the designed program capability classes: id, verb, object, definition,
                      origin (reuse-89 = a protocol 31 CAP class, reuse-capop = a 2-R73 op,
                      new), optional merge note, and the (verb, object) candidate pairs it owns
  SERVICE_ACTIONS / SERVICE_GROUPS / SERVICE_CELLS   the service action matrix (10 actions x
                      {systemd, launchd, openrc}) — per cell tool, form, token, kind, status, note
  KNOB_OPS / KNOB_FAMILIES / KNOB_CELLS              the knob operation matrix (get/set/persist/
                      enumerate x {sysctl, defaults, proc-sys, modprobe-param, kconfig,
                      nix-option, sysctl.d})
  DOMAINS             the SYSTEM-correspondence domains that carry candidate capabilities
                      (identity, storage, network, firewall, scheduling, logging, time, boot)
  DEV_VERBS / ENGINE_VERBS   the development and engine census plans (candidates to build next)

Nothing here is a fact: every cell is a candidate that the builders confirm against the captured
docs / enumerator catalogue / ledger knob stores (protocol 34 §4.2). Unconfirmed candidates stay
residue.
"""
from __future__ import annotations

import re

# --------------------------------------------------------------------------- programs: lexicons
VERBS = {
    "search": r"\b(search|searches|find|finds|grep|greps|look for|looks for|lookup|match|select lines|scan|scans)\b",
    "list": r"\b(list|lists|enumerate|enumerates|display|displays|show|shows|print|prints|report|reports|dump|dumps|output|outputs)\b",
    "copy": r"\b(copy|copies|duplicate|duplicates|clone|clones|mirror|mirrors)\b",
    "move": r"\b(move|moves|rename|renames|relocate)\b",
    "remove": r"\b(remove|removes|delete|deletes|erase|erases|unlink|unlinks|purge|purges|clean|cleans|prune|prunes|destroy|destroys)\b",
    "create": r"\b(create|creates|make|makes|mkdir|generate|generates|new|build|builds|construct)\b",
    "compress": r"\b(compress|compresses|pack|packs|archive|archives|zip|zips|bundle)\b",
    "decompress": r"\b(decompress|decompresses|unpack|unpacks|extract|extracts|expand|expands|unzip|untar)\b",
    "download": r"\b(download|downloads|fetch|fetches|retrieve|retrieves|get)\b",
    "upload": r"\b(upload|uploads|send|sends|post|posts|push|pushes|publish|publishes)\b",
    "hash": r"\b(hash|hashes|digest|digests|checksum|checksums)\b",
    "compare": r"\b(compare|compares|diff|diffs|difference|differences)\b",
    "sort": r"\b(sort|sorts|order|orders|shuffle|shuffles|randomi[sz]e)\b",
    "convert": r"\b(convert|converts|transform|transforms|translate|translates|encode|encodes|decode|decodes)\b",
    "edit": r"\b(edit|edits|modify|modifies|change|changes|update|updates|patch|patches|replace|replaces|substitute)\b",
    "set": r"\b(set|sets|write|writes|assign|configure|configures|enable|enables|disable|disables|toggle)\b",
    "show-config": r"\b(get|gets|query|queries|read|reads|view|views)\b",
    "start": r"\b(start|starts|launch|launches|run|runs|execute|executes|activate|boot|invoke)\b",
    "stop": r"\b(stop|stops|kill|kills|terminate|terminates|shutdown|halt|reboot|restart|restarts|reload|reloads)\b",
    "mount": r"\b(mount|mounts|umount|unmount|umounts)\b",
    "check": r"\b(check|checks|test|tests|verify|verifies|validate|validates|diagnose|diagnoses|inspect|inspects|probe)\b",
    "install": r"\b(install|installs|upgrade|upgrades|uninstall|remove package)\b",
    "commit": r"\b(commit|commits|record changes|stage|stages)\b",
    "merge": r"\b(merge|merges|rebase|cherry-pick|apply|applies)\b",
    "sync": r"\b(sync|syncs|synchroni[sz]e|flush|flushes|resynchroni[sz]e)\b",
    "count": r"\b(count|counts|summari[sz]e|tally)\b",
    "kill": r"\b(kill|kills|signal|signals|terminate)\b",
    "ping": r"\b(ping|pings|ping6|traceroute|tracepath)\b",
    "join": r"\b(join|joins|concatenate|concat|split|splits|cut|cuts|combine|combines)\b",
    "sign": r"\b(sign|signs|encrypt|encrypts|decrypt|decrypts|seal|verify signature)\b",
    "wait": r"\b(sleep|sleeps|wait|waits|delay|delays)\b",
    "identify": r"\b(identify|identifies|determine|determines|detect|detects|classify)\b",
    "locate": r"\b(which|whereis|locate|locates|find where)\b",
    "link": r"\b(link|links|symlink|hardlink)\b",
    "package": r"\b(package|packages|dpkg|rpm|install package|apt)\b",
}
OBJECTS = [
    ("file-tree", r"\b(director(y|ies)|tree|trees|recursive|recursively|folder|folders|hierarchy)\b"),
    ("text", r"\b(text|string|strings|pattern|patterns|regex|regexp|regular expression|line|lines|word|words|character|characters|content|contents|file contents)\b"),
    ("file", r"\b(file|files|filename|filenames|path|paths)\b"),
    ("process", r"\b(process|processes|pid|pids|program|programs|daemon|daemons|job|jobs)\b"),
    ("package", r"\b(package|packages|dpkg|rpm|deb|repository packages)\b"),
    ("url", r"\b(url|urls|http|https|ftp|web|webpage|page|host url)\b"),
    ("archive", r"\b(archive|archives|tar|zip|cpio|bzip2|gzip|xz|zstd|compressed)\b"),
    ("checksum", r"\b(checksum|checksums|hash|digest|digests|crc32|md5|sha1|sha256|sha512|signature)\b"),
    ("device", r"\b(device|devices|disk|disks|partition|partitions|block|sector|sectors|drive|drives|filesystem|filesystems|volume|volumes)\b"),
    ("user", r"\b(user|users|account|accounts|group|groups|password|passwords|login|login name)\b"),
    ("service", r"\b(service|services|unit|units|daemon|daemons|systemd|init script|boot)\b"),
    ("job", r"\b(cron|crontab|at job|scheduled|schedule|timer|timers|job|jobs|queue)\b"),
    ("network", r"\b(network|networks|interface|interfaces|route|routes|routing|address|addresses|arp|ip|ethernet|bridge|socket|sockets|port|ports|dns|hostname)\b"),
    ("mount", r"\b(mount|mounts|mount point|filesystem table|fstab|swap|unmount)\b"),
    ("key", r"\b(key|keys|secret|secrets|passphrase|gpg|pgp|certificate|certificates|cert|trust)\b"),
    ("repo", r"\b(repository|repositories|repo|repos|remote|remotes|upstream)\b"),
    ("commit", r"\b(commit|commits|revision|revisions|history|object|objects|refs|branch|branches|tag|tags)\b"),
    ("config", r"\b(config|configs|configuration|option|options|setting|settings|key-value|parameter|parameters|variable|variables|environment|property|properties|attribute|attributes|preference|preferences)\b"),
    ("log", r"\b(log|logs|journal|syslog|message|messages|record|records|event|events)\b"),
    ("date", r"\b(date|time|clock|timestamp|timestamps|calendar|timezone|zone|epoch)\b"),
    ("output", r"\b(output|stdout|stderr|stream|fd|descriptor|descriptors|pipe|buffer)\b"),
    ("metadata", r"\b(metadata|inode|inodes|stat|status|size|sizes|mode|permission|permissions|owner|ownership|mtime|atime|ctime|type)\b"),
    ("kernel", r"\b(kernel|module|modules|sysctl|boot parameters|kernel variables|kconfig)\b"),
    ("binary", r"\b(binary|binaries|executable|executables|elf|object file|symbol|symbols|library|libraries|shared object|instruction|instructions)\b"),
    ("source", r"\b(source|sources|source code|code|grammar|program text|script|scripts|makefile|target)\b"),
    ("serial", r"\b(serial|i2c|spi|usb|bus|gpio|modem|tty|terminal|console|pty|virtual terminal)\b"),
    ("format", r"\b(format|formats|encoding|character set|charset|base64|hex|octal|binary format|decimal)\b"),
    ("temp", r"\b(temp|temporary|tmp|temp file|named pipe)\b"),
    ("locale", r"\b(locale|locales|keyboard|keymap|font|fonts|input method)\b"),
]
VERB_RE = {k: re.compile(v) for k, v in VERBS.items()}
OBJECT_RE = [(k, re.compile(v)) for k, v in OBJECTS]
SKIP_PHRASE = re.compile(r"^(no help|timeout:|usage:|unknown|copyright|busybox v|g?nu |this is|send control|cmd |[a-z0-9_.-]+ -[\[a-z])", re.I)


def extract(phrase: str):
    """Read (verb, object) out of one English phrase; None when no verb is recognised."""
    p = (phrase or "").strip().replace("\n", " ")
    if len(p) < 4 or SKIP_PHRASE.match(p):
        return None
    pl = p.lower()
    head = " ".join(pl.split()[:14])
    v, best = None, None
    for k, rx in VERB_RE.items():
        m = rx.search(head)
        if m and (best is None or m.start() < best):
            best, v = m.start(), k
    if v is None:
        return None
    o = None
    for k, rx in OBJECT_RE:
        if rx.search(pl):
            o = k
            break
    return (v, o or "unspecified")


# --------------------------------------------------------------------------- programs: classes
# origin: reuse-89 (CAP-classes.json, protocol 31), reuse-capop (2-R73 op), new (additive, 2-R75)
CLASSES = [
    # --- text & files
    {"id": "capability:regex-search-text", "verb": "search", "object": "text", "origin": "reuse-89",
     "definition": "search text lines for a pattern or regular expression", "pairs": [("search", "text")]},
    {"id": "capability:search-file", "verb": "search", "object": "file", "origin": "new",
     "definition": "search files for a name or content match", "pairs": [("search", "file")]},
    {"id": "capability:find-files", "verb": "search", "object": "file-tree", "origin": "reuse-89",
     "definition": "walk a directory tree selecting files by predicate", "pairs": [("search", "file-tree")]},
    {"id": "capability:print-file", "verb": "show", "object": "file", "origin": "new",
     "definition": "write a file or stream to the standard output",
     "pairs": [("list", "file"), ("list", "text"), ("list", "output")]},
    {"id": "capability:create-file", "verb": "create", "object": "file", "origin": "new",
     "definition": "create or touch a file", "pairs": [("create", "file")]},
    {"id": "capability:remove-files", "verb": "remove", "object": "file", "origin": "reuse-89",
     "definition": "remove files", "pairs": [("remove", "file")]},
    {"id": "capability:remove-directory", "verb": "remove", "object": "file-tree", "origin": "reuse-89",
     "definition": "remove a directory or directory tree", "pairs": [("remove", "file-tree")]},
    {"id": "capability:copy-files", "verb": "copy", "object": "file", "origin": "reuse-89",
     "definition": "copy files and directory trees", "pairs": [("copy", "file"), ("copy", "file-tree")]},
    {"id": "capability:move-rename", "verb": "move", "object": "file", "origin": "reuse-89",
     "definition": "move or rename files", "pairs": [("move", "file"), ("move", "file-tree")]},
    {"id": "capability:list-directory", "verb": "list", "object": "file-tree", "origin": "reuse-89",
     "definition": "list a directory", "pairs": [("list", "file-tree")]},
    {"id": "capability:make-directory", "verb": "create", "object": "file-tree", "origin": "reuse-89",
     "definition": "create directories", "pairs": [("create", "file-tree")]},
    {"id": "capability:edit-file", "verb": "edit", "object": "file", "origin": "new",
     "definition": "edit, patch or substitute the content of a file or text stream",
     "pairs": [("edit", "file"), ("edit", "text")]},
    {"id": "capability:stat-file", "verb": "show", "object": "metadata", "origin": "reuse-89",
     "definition": "report file metadata (size, inode, mode, times)",
     "pairs": [("show-config", "file"), ("list", "metadata")]},
    {"id": "capability:identify-file-type", "verb": "identify", "object": "file", "origin": "reuse-89",
     "definition": "identify a file type by content", "pairs": [("identify", "file")]},
    {"id": "capability:locate-file", "verb": "locate", "object": "file", "origin": "new",
     "definition": "locate a file by name in the filesystem", "pairs": [("locate", "file")]},
    {"id": "capability:convert-file", "verb": "convert", "object": "file", "origin": "reuse-89",
     "definition": "convert a file or text between formats or character sets", "merge": "subsumes capability:convert-charset",
     "pairs": [("convert", "file"), ("convert", "text"), ("convert", "format")]},
    {"id": "capability:compare-text", "verb": "compare", "object": "text", "origin": "reuse-89",
     "definition": "compare two files or text streams", "pairs": [("compare", "text"), ("compare", "file")]},
    # --- streams, lines, encoding
    {"id": "capability:sort-lines", "verb": "sort", "object": "text", "origin": "reuse-89",
     "definition": "sort (or merge sorted) lines of text",
     "pairs": [("sort", "text"), ("sort", "file"), ("merge", "file"), ("merge", "text")]},
    {"id": "capability:cut-fields", "verb": "select", "object": "text", "origin": "reuse-89",
     "definition": "select, cut, split or join fields and lines",
     "pairs": [("join", "text"), ("join", "file")]},
    {"id": "capability:count-lines", "verb": "count", "object": "text", "origin": "reuse-89",
     "definition": "count lines, words or bytes", "pairs": [("count", "text"), ("count", "file")]},
    # --- archives, compression, checksums
    {"id": "capability:compress-data", "verb": "compress", "object": "file", "origin": "new",
     "definition": "compress data with an algorithm (gzip, xz, bzip2, zstd …)",
     "merge": "subsumes capability:compress-xz, capability:compress-gzip, capability:compress-bzip2, capability:compress-zstd",
     "pairs": [("compress", "file"), ("compress", "text")]},
    {"id": "capability:decompress-data", "verb": "decompress", "object": "file", "origin": "new",
     "definition": "decompress data compressed by a compression algorithm",
     "pairs": [("decompress", "file"), ("decompress", "text")]},
    {"id": "capability:create-archive", "verb": "archive", "object": "archive", "origin": "reuse-89",
     "definition": "create an archive from files", "pairs": [("create", "archive"), ("compress", "archive")]},
    {"id": "capability:extract-archive", "verb": "extract", "object": "archive", "origin": "reuse-89",
     "definition": "extract or list an archive", "pairs": [("decompress", "archive")]},
    {"id": "capability:hash-file", "verb": "hash", "object": "file", "origin": "new",
     "definition": "compute or verify a cryptographic checksum of a file",
     "merge": "subsumes capability:hash-sha256, capability:hash-md5",
     "pairs": [("hash", "file"), ("hash", "checksum"), ("check", "checksum"), ("list", "checksum")]},
    {"id": "capability:sign-file", "verb": "sign", "object": "file", "origin": "reuse-89",
     "definition": "sign or verify a file or object", "pairs": [("sign", "file")]},
    # --- processes
    {"id": "capability:list-processes", "verb": "list", "object": "process", "origin": "reuse-89",
     "definition": "list or search the running process table",
     "pairs": [("list", "process"), ("search", "process")]},
    {"id": "capability:run-process", "verb": "run", "object": "process", "origin": "new",
     "definition": "run a program or command", "pairs": [("start", "process")]},
    {"id": "capability:signal-process", "verb": "signal", "object": "process", "origin": "reuse-89",
     "definition": "send a signal to a process", "pairs": [("stop", "process"), ("kill", "process")]},
    {"id": "capability:configure-process", "verb": "set", "object": "process", "origin": "new",
     "definition": "change a process attribute (priority, limits, environment)", "pairs": [("set", "process")]},
    # --- devices, kernel
    {"id": "capability:block-device-list", "verb": "list", "object": "device", "origin": "reuse-89",
     "definition": "list block devices and their partitions", "pairs": [("list", "device")]},
    {"id": "capability:check-device", "verb": "check", "object": "device", "origin": "new",
     "definition": "check, verify or repair a block device or filesystem", "pairs": [("check", "device")]},
    {"id": "capability:configure-device", "verb": "set", "object": "device", "origin": "new",
     "definition": "set a device or filesystem attribute", "pairs": [("set", "device"), ("edit", "device")]},
    {"id": "capability:create-device-node", "verb": "create", "object": "device", "origin": "new",
     "definition": "create a device node or device mapping", "pairs": [("create", "device")]},
    {"id": "capability:kernel-module-control", "verb": "manage", "object": "kernel", "origin": "reuse-89",
     "definition": "load, unload, list or parameterise kernel modules",
     "pairs": [("list", "kernel"), ("set", "kernel"), ("check", "kernel")]},
    {"id": "capability:mount-filesystem", "verb": "mount", "object": "mount", "origin": "new",
     "definition": "mount or unmount a filesystem", "pairs": [("mount", "mount"), ("mount", "file"), ("mount", "file-tree"), ("mount", "device")]},
    # --- users, config, system
    {"id": "capability:list-users", "verb": "list", "object": "user", "origin": "new",
     "definition": "list user accounts or groups", "pairs": [("list", "user")]},
    {"id": "capability:create-user", "verb": "create", "object": "user", "origin": "new",
     "definition": "create a user account or group", "pairs": [("create", "user")]},
    {"id": "capability:modify-user", "verb": "edit", "object": "user", "origin": "new",
     "definition": "modify a user account, group membership or password", "pairs": [("edit", "user")]},
    {"id": "capability:knob-get", "verb": "get", "object": "config", "origin": "new", "system": True,
     "definition": "read the current value of a configuration knob",
     "pairs": [("show-config", "config")]},
    {"id": "capability:knob-set", "verb": "set", "object": "config", "origin": "new", "system": True,
     "definition": "set the value of a configuration knob",
     "pairs": [("set", "config"), ("edit", "config")]},
    {"id": "capability:knob-list", "verb": "list", "object": "config", "origin": "new", "system": True,
     "definition": "enumerate the configuration knobs of a surface", "pairs": [("list", "config")]},
    {"id": "capability:manage-key", "verb": "manage", "object": "key", "origin": "new",
     "definition": "create, list or inspect keys and certificates", "pairs": [("list", "key"), ("create", "key")]},
    {"id": "capability:service-start", "verb": "start", "object": "service", "origin": "new", "system": True,
     "definition": "start a managed service", "pairs": [("start", "service")]},
    {"id": "capability:service-status", "verb": "show", "object": "service", "origin": "new", "system": True,
     "definition": "show the state of a managed service or list the services",
     "pairs": [("list", "service"), ("show-config", "service")]},
    {"id": "capability:date-time", "verb": "show", "object": "date", "origin": "reuse-89",
     "definition": "print or set the system date and time", "pairs": [("list", "date"), ("show-config", "date")]},
    {"id": "capability:net-interface-config", "verb": "list", "object": "network", "origin": "reuse-89",
     "definition": "inspect and configure network interfaces and routes",
     "pairs": [("list", "network"), ("show-config", "network")]},
    {"id": "capability:download-url", "verb": "download", "object": "file", "origin": "reuse-89",
     "definition": "download a file or resource from a URL",
     "merge": "subsumes capability:http-fetch",
     "pairs": [("download", "file"), ("download", "url")]},
    {"id": "capability:upload-url", "verb": "upload", "object": "file", "origin": "new",
     "definition": "upload a file to a remote host or URL", "pairs": [("upload", "file"), ("upload", "url")]},
    {"id": "capability:version-control-commit", "verb": "commit", "object": "commit", "origin": "new",
     "definition": "record changes to a version-control repository",
     "pairs": [("commit", "commit"), ("create", "commit")]},
    {"id": "capability:manage-package", "verb": "manage", "object": "package", "origin": "new",
     "definition": "install, remove, upgrade or query packages",
     "merge": "umbrella for the 2-R73 package operation matrix (capability:install-package …)",
     "pairs": [("package", "package")]},
    {"id": "capability:installed-package-query", "verb": "list", "object": "package", "origin": "reuse-89",
     "definition": "query installed packages and file ownership", "pairs": [("list", "package")]},
    {"id": "capability:compile-source", "verb": "build", "object": "source", "origin": "new",
     "definition": "build or compile a source file, grammar or target",
     "pairs": [("create", "source")]},
]

# --------------------------------------------------------------------------- system: service actions
# groups: systemd (6 families), launchd (macos), openrc (gentoo, alpine)
SERVICE_GROUPS = {
    "systemd": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos"],
                "docs": ["ubuntu/1/systemctl.json", "ubuntu/1/systemd.json", "ubuntu/5/systemd.service.json",
                         "ubuntu/1/journalctl.json", "nixos/1/systemctl.json"]},
    "launchd": {"families": ["macos"],
                "docs": ["macos/1/launchctl.json", "macos/5/launchd.plist.json", "macos/1/log.json"]},
    "openrc": {"families": ["gentoo", "alpine"],
               "docs": ["gentoo/8/rc-service.json", "gentoo/8/rc-update.json", "gentoo/8/openrc-run.json",
                        "gentoo/8/openrc.json"]},
}
SERVICE_ACTIONS = [
    ("start", "capability:service-start", "start a managed service"),
    ("stop", "capability:service-stop", "stop a managed service"),
    ("restart", "capability:service-restart", "restart a managed service"),
    ("reload", "capability:service-reload", "reload a service's configuration without a restart"),
    ("enable", "capability:service-enable", "enable a service to start at boot"),
    ("disable", "capability:service-disable", "disable a service from starting at boot"),
    ("mask", "capability:service-mask", "mask a service so it cannot be started"),
    ("status", "capability:service-status", "show the state of a service"),
    ("list", "capability:service-list", "list the managed services and their state"),
    ("logs", "capability:service-logs", "read the log records of a service"),
]
# cell = (action, group, tool, form, token, kind, status, note)
SERVICE_CELLS = [
    ("start", "systemd", "systemctl", "systemctl start <unit>", "start", "subcommand", "present", "unit or .service name"),
    ("stop", "systemd", "systemctl", "systemctl stop <unit>", "stop", "subcommand", "present", None),
    ("restart", "systemd", "systemctl", "systemctl restart <unit>", "restart", "subcommand", "present", None),
    ("reload", "systemd", "systemctl", "systemctl reload <unit>", "reload", "subcommand", "partial", "only units with ExecReload"),
    ("enable", "systemd", "systemctl", "systemctl enable <unit>", "enable", "subcommand", "present", "creates the .wants link"),
    ("disable", "systemd", "systemctl", "systemctl disable <unit>", "disable", "subcommand", "present", None),
    ("mask", "systemd", "systemctl", "systemctl mask <unit>", "mask", "subcommand", "present", "symlink to /dev/null"),
    ("status", "systemd", "systemctl", "systemctl status <unit>", "status", "subcommand", "present", None),
    ("list", "systemd", "systemctl", "systemctl list-units --all", "list-units", "subcommand", "present", "enumerator E-002"),
    ("logs", "systemd", "journalctl", "journalctl -u <unit>", "journalctl", "subcommand", "present", "journal is the log store (E-002 family)"),

    ("start", "launchd", "launchctl", "launchctl load -w <plist>", "load", "subcommand", "present", "plist path in a launchd search dir"),
    ("stop", "launchd", "launchctl", "launchctl unload <plist>", "unload", "subcommand", "present", None),
    ("restart", "launchd", "launchctl", "launchctl unload <plist> && launchctl load -w <plist>", "load", "subcommand", "partial", "no single restart verb in the captured page; stop+start composition (kickstart -k not evidenced)"),
    ("reload", "launchd", "launchctl", None, None, None, "absent", "launchd has no reload verb; a changed plist is re-read by unload+load (that is restart)"),
    ("enable", "launchd", "launchctl", "launchctl load -w <plist>", "load", "subcommand", "present", "-w clears the disabled override"),
    ("disable", "launchd", "launchctl", "launchctl unload -w <plist>", "unload", "subcommand", "present", "-w writes the disabled override"),
    ("mask", "launchd", "launchctl", None, None, None, "absent", "no mask verb; disabling by override is the equivalent (see capability:service-disable)"),
    ("status", "launchd", "launchctl", "launchctl print system/<label>", "print", "subcommand", "present", "enumerator E-036"),
    ("list", "launchd", "launchctl", "launchctl list", "list", "subcommand", "present", "enumerator E-030"),
    ("logs", "launchd", "log", "log show --predicate 'process == \"<label>\"'", "log", "subcommand", "partial", "unified log, not a per-service journal; label → process mapping is curated"),

    ("start", "openrc", "rc-service", "rc-service <svc> start", "start", "subcommand", "present", "openrc-run command"),
    ("stop", "openrc", "rc-service", "rc-service <svc> stop", "stop", "subcommand", "present", "openrc-run command"),
    ("restart", "openrc", "rc-service", "rc-service <svc> restart", "restart", "subcommand", "present", "openrc-run command"),
    ("reload", "openrc", "rc-service", "rc-service <svc> reload", "reload", "subcommand", "partial", "only services whose init script implements reload"),
    ("enable", "openrc", "rc-update", "rc-update add <svc> default", "add", "subcommand", "present", "runlevel symlink in /etc/runlevels"),
    ("disable", "openrc", "rc-update", "rc-update delete <svc> default", "delete", "subcommand", "present", None),
    ("mask", "openrc", "rc-update", None, None, None, "absent", "OpenRC has no mask verb; disabling (rc-update delete) is the equivalent"),
    ("status", "openrc", "rc-service", "rc-service <svc> status", "status", "subcommand", "present", "enumerator E-027"),
    ("list", "openrc", "rc-update", "rc-update show -v", "show", "subcommand", "present", "enumerator E-022"),
    ("logs", "openrc", "rc-service", None, None, None, "absent", "OpenRC has no per-service log query; logs go to the system logger"),
]

# --------------------------------------------------------------------------- system: knob ops
KNOB_FAMILIES = {
    "sysctl": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine", "macos"],
               "docs": ["ubuntu/8/sysctl.json", "macos/8/sysctl.json"], "l2": True,
               "surface": {"files": ["/etc/sysctl.conf"], "env": []}},
    "defaults": {"families": ["macos"], "docs": ["macos/1/defaults.json"], "l2": True,
                 "surface": {"files": ["~/Library/Preferences/<domain>.plist"], "env": []}},
    "proc-sys": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine"],
                 "docs": ["ubuntu/8/sysctl.json"], "l2": False, "surface": {"files": ["/proc/sys/<path>"], "env": []}},
    "modprobe-param": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo"],
                       "docs": ["ubuntu/8/modprobe.json", "ubuntu/5/modprobe.d.json"], "l2": True,
                       "surface": {"files": ["/etc/modprobe.d/*.conf", "/sys/module/<mod>/parameters/*"], "env": []}},
    "kconfig": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo", "alpine"],
                "docs": [], "l2": True, "knob_store": "knob:kconfig:",
                "surface": {"files": ["<build>/.config"], "env": []}},
    "nix-option": {"families": ["nixos"], "docs": ["nixos/5/configuration.nix.json", "nixos/5/nix.conf.json"],
                   "l2": True, "knob_store": "knob:nix:",
                   "surface": {"files": ["/etc/nixos/configuration.nix"], "env": []}},
    "sysctl-d": {"families": ["ubuntu", "debian", "fedora", "opensuse", "arch", "nixos", "gentoo"],
                 "docs": ["ubuntu/5/sysctl.d.json", "arch/5/sysctl.d.json"], "l2": True,
                 "surface": {"files": ["/etc/sysctl.d/*.conf"], "env": []}},
}
KNOB_OPS = [
    ("get", "capability:knob-get", "read the current value of a knob"),
    ("set", "capability:knob-set", "set the value of a knob at runtime"),
    ("persist", "capability:knob-persist", "make a knob value durable across reboots"),
    ("enumerate", "capability:knob-list", "enumerate the available knobs"),
]
KNOB_CELLS = [
    ("get", "sysctl", "sysctl", "sysctl <name>", "variable", "subcommand", "present", "sysctl reads a variable by name"),
    ("set", "sysctl", "sysctl", "sysctl -w <name>=<value>", "-w", "flag", "present", "root"),
    ("persist", "sysctl", "sysctl", "sysctl -p <file>", "-p", "flag", "partial", "apply a file; persistence is the /etc/sysctl.conf or sysctl.d file itself"),
    ("enumerate", "sysctl", "sysctl", "sysctl -a", "--all", "flag", "present", "enumerator E-047"),

    ("get", "defaults", "defaults", "defaults read <domain> [key]", "read", "subcommand", "present", None),
    ("set", "defaults", "defaults", "defaults write <domain> <key> <value>", "write", "subcommand", "present", None),
    ("persist", "defaults", "defaults", "defaults write <domain> <key> <value>", "write", "subcommand", "present", "the write is the plist record; persistence is by construction"),
    ("enumerate", "defaults", "defaults", "defaults domains", "domains", "subcommand", "present", "enumerator: macos.defaults class"),

    ("get", "proc-sys", "cat", "cat /proc/sys/<path>", "/proc/sys", "file", "present", "kernel interface; E-052"),
    ("set", "proc-sys", "sh", "echo <value> > /proc/sys/<path>", "/proc/sys", "file", "present", "root; runtime only"),
    ("persist", "proc-sys", None, None, None, None, "absent", "/proc/sys writes are runtime-only; persistence is the sysctl.d / sysctl.conf file surface"),
    ("enumerate", "proc-sys", "find", "find /proc/sys -type f", "/proc/sys", "file", "present", "enumerator E-049"),

    ("get", "modprobe-param", "cat", "cat /sys/module/<mod>/parameters/<param>", "parameters", "file", "present", "E-058"),
    ("set", "modprobe-param", "modprobe", "modprobe <mod> <param>=<value>", "module parameters", "subcommand", "present", "at load; /sys/module/<mod>/parameters/<p> is the runtime form (root)"),
    ("persist", "modprobe-param", "modprobe", "options <mod> <param>=<value>   # /etc/modprobe.d/<name>.conf", "options", "config", "present", "modprobe.d(5) options directive"),
    ("enumerate", "modprobe-param", "systool", "cat /sys/module/*/parameters/*", "parameters", "file", "present", "E-058"),

    ("get", "kconfig", "kconfig-db", "read CONFIG_<SYM> from <build>/.config", "CONFIG_", "config", "present", "knob store: 17,579 knob:kconfig subjects in the ledger"),
    ("set", "kconfig", None, None, None, None, "absent", "compile-time only: the symbol is changed by editing .config (menuconfig) and rebuilding; no runtime setter"),
    ("persist", "kconfig", "kconfig-db", "CONFIG_<SYM>=y in <build>/.config", "CONFIG_", "config", "present", "the .config file is the persisted declaration"),
    ("enumerate", "kconfig", "kconfig-db", "all symbols of the Kconfig database", "CONFIG_", "config", "present", "knob store: 17,579 symbols"),

    ("get", "nix-option", "nixos-option", "nixos-option <option>", "option", "subcommand", "present", "E-043; knob store 27,566 knob:nix subjects"),
    ("set", "nix-option", "nixos-rebuild", "edit configuration.nix; nixos-rebuild switch", "configuration.nix", "config", "present", "declarative: set and persist are the same act"),
    ("persist", "nix-option", "nixos-rebuild", "configuration.nix attributes", "configuration.nix", "config", "present", "declarative by construction"),
    ("enumerate", "nix-option", "nixos-option", "nixos-option -r <prefix>", "option", "subcommand", "present", "E-043"),

    ("get", "sysctl-d", "sh", "read the key entry in /etc/sysctl.d/<n>.conf", "/etc/sysctl.d", "file", "present", None),
    ("set", "sysctl-d", "sh", "edit /etc/sysctl.d/<n>.conf; sysctl --system", "sysctl.d", "file", "present", "root"),
    ("persist", "sysctl-d", "systemd-sysctl", "systemd-sysctl.service reads /etc/sysctl.d/*.conf at boot", "systemd-sysctl", "config", "present", "sysctl.d(5)"),
    ("enumerate", "sysctl-d", "sh", "ls /etc/sysctl.d/*.conf", "/etc/sysctl.d/*.conf", "file", "present", None),
]

# --------------------------------------------------------------------------- system: domains
# classes of SYSTEM-catalogue that belong to a named action domain (2-R65 correspondence pairs)
DOMAINS = {
    "identity": ["identity.accounts", "identity.authn", "identity.directory", "identity.privilege"],
    "storage": ["storage.mounts", "storage.block", "storage.attributes"],
    "network": ["network.interfaces", "network.addressing", "network.listeners", "network.config-sources"],
    "firewall": ["policy.firewall", "policy.mac", "policy.audit-integrity"],
    "scheduling": ["scheduling.jobs"],
    "logging": ["logging.config", "diagnostics.capture"],
    "time": ["locale.time-input", "env.defaults"],
    "boot": ["boot.chain", "boot.trust", "kernel.modules", "kernel.knobs"],
}
# counterpart tools per family group, curated (T5) — used for the domain candidate records
DOMAIN_TOOLS = {
    "identity": {"systemd": ["useradd", "usermod", "userdel", "groupadd", "gpasswd", "passwd", "chpasswd", "getent", "id", "loginctl"],
                 "openrc": ["useradd", "usermod", "userdel", "groupadd", "passwd", "getent", "id"],
                 "macos": ["dscl", "dseditgroup", "sysadminctl", "passwd", "id"]},
    "storage": {"systemd": ["mount", "umount", "findmnt", "lsblk", "blkid", "df", "swapon", "xfs_repair", "fsck"],
                "openrc": ["mount", "umount", "findmnt", "lsblk", "blkid", "df", "fsck"],
                "macos": ["diskutil", "mount", "df", "hdiutil"]},
    "network": {"systemd": ["ip", "ss", "resolvectl", "networkctl"], "openrc": ["ip", "ss"],
                "macos": ["ifconfig", "netstat", "route", "scutil", "networksetup"]},
    "firewall": {"systemd": ["nft", "iptables", "ufw", "firewall-cmd", "auditctl"], "openrc": ["iptables", "nft", "auditctl"],
                 "macos": ["pfctl", "socketfilterfw"]},
    "scheduling": {"systemd": ["crontab", "at", "systemd-run", "systemctl list-timers"], "openrc": ["crontab", "at"],
                   "macos": ["crontab", "at", "launchctl", "launchd.plist"]},
    "logging": {"systemd": ["journalctl", "logger", "systemctl", "dmesg"], "openrc": ["logger", "dmesg", "rsyslogd"],
                "macos": ["log", "logger", "dmesg"]},
    "time": {"systemd": ["timedatectl", "date", "chronyd", "localectl"], "openrc": ["date", "chronyd", "openrc"],
             "macos": ["date", "systemsetup", "launchd"]},
    "boot": {"systemd": ["grub-mkconfig", "efibootmgr", "bootctl", "dracut", "mkinitcpio", "systemctl"],
             "openrc": ["grub-mkconfig", "efibootmgr", "lsinitramfs"],
             "macos": ["nvram", "bless", "csrutil", "launchctl", "kmutil"]},
}

# --------------------------------------------------------------------------- dev / engine plan
DEV_VERBS = [
    ("compile", "capability:compile-source-file", "compile a source file to an object or executable", ["gcc", "clang", "javac", "go build", "cargo build", "tsc"]),
    ("link", "capability:link-object-files", "link object files into a binary or library", ["ld", "lld", "ar", "ranlib"]),
    ("archive-object", "capability:archive-object-files", "archive object files into a static library", ["ar", "libtool"]),
    ("run-tests", "capability:run-tests", "run a project's test suite", ["ctest", "pytest", "cargo test", "go test", "npm test"]),
    ("lint", "capability:lint-source", "lint source code for defects and style", ["gcc -fanalyzer", "clang-tidy", "ruff", "eslint", "shellcheck"]),
    ("format", "capability:format-source", "format source code to a style", ["clang-format", "gofmt", "black", "prettier", "rustfmt"]),
    ("debug", "capability:debug-program", "debug a program under a debugger", ["gdb", "lldb"]),
    ("profile", "capability:profile-program", "profile a program's runtime behaviour", ["perf", "valgrind", "strace", "ltrace"]),
    ("package", "capability:package-build", "build a distributable package or artifact", ["make", "cmake", "meson", "cargo package", "dpkg-buildpackage"]),
    ("sign", "capability:sign-artifact", "sign a build artifact or release", ["gpg", "codesign", "cosign"]),
    ("vcs-commit", "capability:version-control-commit", "record changes to a version-control repository", ["git", "hg", "svn"]),
    ("vcs-diff", "capability:version-control-diff", "show changes between revisions or worktree", ["git diff", "hg diff"]),
    ("vcs-branch", "capability:version-control-branch", "create, list or switch branches", ["git branch", "git switch"]),
    ("vcs-merge", "capability:version-control-merge", "merge revisions or branches", ["git merge", "git rebase", "git cherry-pick"]),
    ("vcs-push", "capability:version-control-push", "publish commits to a remote", ["git push"]),
    ("vcs-fetch", "capability:version-control-fetch", "fetch revisions from a remote", ["git fetch", "git pull"]),
]
ENGINE_VERBS = [
    ("query-graph", "capability:query-graph", "query the knowledge graph for nodes or edges", ["claims/cli.py query", "graph query catalogue (protocol 24)"]),
    ("resolve-intent", "capability:resolve-intent", "resolve an intent to a routine / implementation", ["resolver rules (protocol 31 §7)"]),
    ("route-task", "capability:route-task", "route a task to a model or family binding", ["model routing (2-R7x)"]),
    ("explain-claim", "capability:explain-claim", "explain a claim with its evidence anchor", ["claims/cli.py query --with-value"]),
    ("trace-chain", "capability:trace-chain", "trace a chain of claims or a routine's steps", ["protocol 24 chains"]),
    ("diff-snapshots", "capability:diff-snapshots", "diff two snapshots or two store releases", ["SURFACE-diff", "claim release diff"]),
    ("assemble-card", "capability:assemble-card", "assemble a card, matrix or census artifact from stores", ["cards/build_cards.py", "capability builders"]),
    ("validate-ledger", "capability:validate-ledger", "validate the claim ledger's schema and anchors", ["claims/validate.py"]),
    ("stats-ledger", "capability:stats-ledger", "report ledger counts by source, tier and class", ["claims/cli.py stats"]),
]

# --------------------------------------------------------------------------- curated map: class -> CAP-89
# a designed class with origin reuse-89 carries its own id; classes listed here map to a CAP id
# whose id differs from the class id (merge target kept authoritative)
MERGE_INTO_89 = {
    "capability:print-file": None,
}
# correspondence candidate names that are the same intent as a designed/curated class
ALIASES = {
    "capability:network-interface": "capability:net-interface-config",
    "capability:process-list": "capability:list-processes",
    "capability:user-list": "capability:list-users",
    "capability:system-knob": "capability:knob-get",
    "capability:kernel-module-list": "capability:kernel-module-control",
}
