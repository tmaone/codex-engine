#!/usr/bin/env python3
"""2-R49 Part B — OS-services landscape inventory across the family snapshots.

usage: os_services_inventory.py [--write]
Reads data/system/<snap>/{services.jsonl,_snapshot.json,manifest.json} and writes
  docs/2-research/data/program-surface/OS-services.json   (per-family service/config counts)
  docs/2-research/data/program-surface/OS-inventory.json  (surfaces captured, per family)
"""
import json
import os
import sys
import collections

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.join(REPO, 'data', 'system')
OUT = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface')
ORDER = ['macos', 'ubuntu', 'debian', 'fedora', 'arch', 'opensuse', 'gentoo', 'nixos', 'alpine']


def main():
    fams = {}
    # 2-R60: one snapshot per family, VM/host capture first, latest date (harvest/snapselect.py)
    if os.path.join(REPO, 'harvest') not in sys.path:
        sys.path.insert(0, os.path.join(REPO, 'harvest'))
    import snapselect
    for c in snapselect.select(roots=[ROOT]):
        snap = c['snapshot']
        sdir = os.path.join(ROOT, snap)
        sj = os.path.join(sdir, '_snapshot.json')
        if not os.path.isfile(sj):
            continue
        s = json.load(open(sj))
        fam = s['family'].split('-')[0]      # ubuntu-26.04 -> ubuntu (canonical id since 2-R60)
        recs = []
        p = os.path.join(sdir, 'services.jsonl')
        if os.path.isfile(p):
            for line in open(p):
                line = line.strip()
                if line:
                    recs.append(json.loads(line))
        by_kind = collections.Counter(r['kind'] for r in recs)
        by_mgr = collections.Counter(r['manager'] for r in recs)
        enab = collections.Counter(r['enablement'] for r in recs)
        with_desc = sum(1 for r in recs if r['description'])
        with_exec = sum(1 for r in recs if r['exec'])
        deps = sum(1 for r in recs if r['after'] or r['requires'] or r['wants'])
        man = json.load(open(os.path.join(sdir, 'manifest.json'))) if os.path.isfile(
            os.path.join(sdir, 'manifest.json')) else {'files': 0, 'bytes': 0}
        tools = s.get('tools', {})
        present = sorted(k for k, v in tools.items() if v == 'present')
        absent_enum = sorted(k for k, v in tools.items() if v == 'absent')
        fams[fam] = {
            'snapshot': snap,
            'os_release': {k: s['os_release'].get(k) for k in ('ID', 'VERSION_ID', 'PRETTY_NAME', 'BUILD_ID') if s['os_release'].get(k)},
            'services': {
                'total': len(recs),
                'by_manager': dict(by_mgr),
                'by_kind': dict(by_kind),
                'timers': by_kind.get('timer', 0), 'sockets': by_kind.get('socket', 0),
                'targets': by_kind.get('target', 0), 'services': by_kind.get('service', 0),
                'plists_daemon': by_kind.get('daemon', 0), 'plists_agent': by_kind.get('agent', 0),
                'init_scripts': by_kind.get('init', 0), 'cron_jobs': by_kind.get('cron_job', 0),
                'enablement': dict(enab),
                'with_description': with_desc,
                'desc_pct': round(100.0 * with_desc / max(1, len(recs)), 1),
                'with_exec': with_exec,
                'with_dependencies': deps,
                'supplemental': sum(1 for r in recs if r.get('supplemental')),
            },
            'etc': s.get('etc', {}),
            'unit_dirs': len(s.get('unit_dirs', [])),
            'enum_files': s.get('enum_files', []),
            'knob_files': s.get('knob_files', []),
            'cron_files': s.get('cron_files', []),
            'tools_present': present,
            'tools_absent': absent_enum,
            'snapshot_files': man.get('files', 0),
            'snapshot_bytes': man.get('bytes', 0),
            'supplement': s.get('supplement'),
            'captured_at': s.get('captured_at', ''),
        }
    out = {'protocol': '25 §3 (system configuration landscape: surfaces, tools, volatility)',
           'round': '2-R49 Part B', 'families': fams}
    inv = {'protocol': '25 §3.1 surfaces × families', 'round': '2-R49 Part B', 'surfaces': {}}
    surfaces = {
        'systemd_units': ['macos', 'ubuntu', 'debian', 'fedora', 'arch', 'opensuse', 'gentoo'],
        'launchd_plists': ['macos'],
        'openrc': ['alpine', 'gentoo'],
        'cron': ['ubuntu'],
        'sysctl_files_and_sysctl_a': None,
        'proc_cmdline': None,
        'modprobe_d_udev_rules': None,
        'etc_tree_inventory': None,
        'enumerator_outputs': None,
    }
    for name in surfaces:
        row = {}
        for fam in ORDER:
            f = fams.get(fam)
            if not f:
                row[fam] = 'no snapshot'
                continue
            if name == 'systemd_units':
                row[fam] = f['services']['by_manager'].get('systemd', 0)
            elif name == 'launchd_plists':
                row[fam] = f['services']['plists_daemon'] + f['services']['plists_agent']
            elif name == 'openrc':
                row[fam] = f['services']['by_manager'].get('openrc', 0)
            elif name == 'cron':
                row[fam] = f['services']['cron_jobs']
            elif name == 'sysctl_files_and_sysctl_a':
                row[fam] = ('sysctl -a' if any('sysctl-a' in k for k in f['knob_files']) else 'no sysctl')
            elif name == 'proc_cmdline':
                row[fam] = 'yes' if any('proc-cmdline' in k for k in f['knob_files']) else 'no (macOS: nvram boot-args)'
            elif name == 'modprobe_d_udev_rules':
                row[fam] = 'yes' if f['knob_files'] else 'no'
            elif name == 'etc_tree_inventory':
                row[fam] = f['etc'].get('entries', 0)
            elif name == 'enumerator_outputs':
                row[fam] = len(f['enum_files'])
        inv['surfaces'][name] = row
    inv['tools'] = {fam: {'present': fams[fam]['tools_present']} for fam in ORDER if fam in fams}
    if '--write' in sys.argv:
        os.makedirs(OUT, exist_ok=True)
        json.dump(out, open(os.path.join(OUT, 'OS-services.json'), 'w'), indent=1)
        json.dump(inv, open(os.path.join(OUT, 'OS-inventory.json'), 'w'), indent=1)
    # report table
    print('| family | services | systemd | launchd | openrc | enab/dis/static/masked | desc % | timers | sockets | cron | etc entries | etc bytes | restricted |')
    print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
    tot = collections.Counter()
    for fam in ORDER:
        f = fams.get(fam)
        if not f:
            continue
        s = f['services']
        e = s['enablement']
        print('| %s | %d | %d | %d | %d | %d/%d/%d/%d | %.1f | %d | %d | %d | %d | %d | %d |' % (
            fam, s['total'], s['by_manager'].get('systemd', 0),
            s['plists_daemon'] + s['plists_agent'], s['by_manager'].get('openrc', 0),
            e.get('enabled', 0), e.get('disabled', 0), e.get('static', 0), e.get('masked', 0),
            s['desc_pct'], s['timers'], s['sockets'], s['cron_jobs'],
            f['etc'].get('entries', 0), f['etc'].get('bytes', 0), f['etc'].get('restricted', 0)))
        tot['services'] += s['total']
        tot['etc'] += f['etc'].get('entries', 0)
        tot['bytes'] += f['etc'].get('bytes', 0)
    print('TOTAL services %d, etc entries %d, etc bytes %d' % (tot['services'], tot['etc'], tot['bytes']))
    print(json.dumps({k: {'kinds': v['services']['by_kind'], 'tools_present': v['tools_present'],
                          'enum': v['enum_files'], 'knobs': v['knob_files']}
                      for k, v in fams.items()}, indent=1))


if __name__ == '__main__':
    main()
