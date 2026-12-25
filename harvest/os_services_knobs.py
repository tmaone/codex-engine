#!/usr/bin/env python3
"""2-R49 Part B (option) — curated system-knob list stub + sysctl.d key capture.

Writes docs/2-research/data/program-surface/OS-knobs.json:
  - per family: the sysctl keys declared in the captured sysctl.d / sysctl.conf files
    (declared layer, static), the /proc/cmdline or boot-args text present, modprobe.d/udev counts
  - curated[]: the 2-R43 system-knob list (82 knobs, LINGUAL-system.json) annotated with the
    snapshot file that declares each knob where the capture has it
"""
import json
import os
import re

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.join(REPO, 'data', 'operating-system')
OUT = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface', 'OS-knobs.json')
LING = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface', 'LINGUAL-system.json')
ORDER = ['macos', 'ubuntu', 'debian', 'fedora', 'arch', 'opensuse', 'gentoo', 'nixos', 'alpine']
SYSCTL_RE = re.compile(r'^\s*([a-zA-Z0-9_.*/-]+)\s*=\s*(.*?)\s*$')


def sysctl_keys(snap):
    """scan every file the snapshot holds that is a sysctl declaration."""
    out = {}
    files = []
    for rel in ('etc/sysctl.d', 'etc/sysctl.conf', 'units/etc/sysctl.d', 'units/usr/lib/sysctl.d',
                'units/run/sysctl.d', 'etc/files/etc/sysctl.conf'):
        base = os.path.join(snap, rel)
        if os.path.isfile(base):
            files.append((rel, base))
        elif os.path.isdir(base):
            for n in sorted(os.listdir(base)):
                p = os.path.join(base, n)
                if os.path.isfile(p) and n.endswith('.conf'):
                    files.append((rel + '/' + n, p))
    for rel, p in files:
        try:
            text = open(p, encoding='utf-8', errors='replace').read()
        except OSError:
            continue
        for line in text.splitlines():
            if line.lstrip().startswith(('#', ';')):
                continue
            m = SYSCTL_RE.match(line)
            if m:
                out[m.group(1)] = m.group(2)
    return out, [f[0] for f in files]


def main():
    fams = {}
    for snap in ORDER:
        d = None
        for n in sorted(os.listdir(ROOT)):
            if n.startswith(snap):
                d = os.path.join(ROOT, n)
                break
        if not d or not os.path.isfile(os.path.join(d, '_snapshot.json')):
            continue
        keys, files = sysctl_keys(d)
        cmdline = ''
        for cand in ('knobs/proc-cmdline.txt', 'knobs/nvram-boot-args.txt'):
            p = os.path.join(d, cand)
            if os.path.isfile(p):
                try:
                    cmdline = open(p, encoding='utf-8', errors='replace').read().strip()[:400]
                except OSError:
                    pass
                break
        modprobe = []
        for rel in ('units/etc/modprobe.d', 'units/usr/lib/modprobe.d', 'units/run/modprobe.d',
                    'units/etc/modules-load.d', 'units/usr/lib/modules-load.d'):
            p = os.path.join(d, rel)
            if os.path.isdir(p):
                modprobe += [rel + '/' + n for n in sorted(os.listdir(p)) if os.path.isfile(os.path.join(p, n))]
        udev_counts = {}
        kp = os.path.join(d, 'knobs', 'udev-rules-list.txt')
        if os.path.isfile(kp):
            lines = open(kp, errors='replace').read().splitlines()
            for i, line in enumerate(lines):
                if line.startswith('/') and '\t' in line:
                    dd, n = line.split('\t')
                    udev_counts[dd] = int(n or 0)
        sysctl_a = 0
        sp = os.path.join(d, 'knobs', 'sysctl-a.txt')
        if os.path.isfile(sp):
            sysctl_a = sum(1 for l in open(sp, errors='replace') if re.match(r'^\S.*[=:]', l))
        fams[snap] = {
            'sysctl_files': files,
            'sysctl_keys': keys,
            'sysctl_key_count': len(keys),
            'sysctl_a_keys': sysctl_a,
            'boot_cmdline': cmdline,
            'modprobe_files': modprobe,
            'udev_rules_dirs': udev_counts,
        }
    curated = []
    if os.path.isfile(LING):
        sj = json.load(open(LING))
        for k in sj.get('knobs', []):
            name = k.get('knob')
            curated.append({
                'knob': name,
                'kind': k.get('kind'),
                'domain': k.get('domain', 'system'),
                'documented': k.get('documented'),
                'page': {f: (v or {}).get('page') for f, v in (k.get('doc') or {}).items()},
                'in_capture': sorted(s for s, f in fams.items() if name and name in f['sysctl_keys']),
            })
    out = {'protocol': '25 §3.1 (system knobs) / §4 (declared plane)',
           'round': '2-R49 Part B (stub)', 'families': fams, 'curated': curated,
           'curated_count': len(curated)}
    json.dump(out, open(OUT, 'w'), indent=1)
    print(json.dumps({s: {'files': len(f['sysctl_files']), 'keys': f['sysctl_key_count'],
                          'sysctl_a': f['sysctl_a_keys'], 'modprobe': len(f['modprobe_files']),
                          'udev_dirs': f['udev_rules_dirs']} for s, f in fams.items()}, indent=1))
    print('curated knobs', len(curated), 'with sysctl.d capture',
          sum(1 for c in curated if c['in_capture']))


if __name__ == '__main__':
    main()
