#!/usr/bin/env python3
"""2-R49 — parse the captured service definitions into records (services.jsonl).

usage: parse_services.py <snapshot-dir> [--quiet]
Reads <snap>/units/ (extracted unit/plist/init trees), <snap>/cron/, <snap>/raw/meta/family.txt.
Writes <snap>/services.jsonl and prints per-family counts (also returned by `counts()`).

Record shape (one per service definition):
  service_id, family, manager, kind, name, description, exec, type, user,
  after / before / requires / wants / binds_to / part_of / conflicts,
  install {wanted_by, required_by, alias, also}, enablement (enabled|disabled|static|masked|
  indirect|unknown), enabled_by, masked, template, runlevels, files, provenance{dir, sha256, bytes, mtime}
"""
from __future__ import annotations

import hashlib
import json
import os
import plistlib
import re
import sys

UNIT_EXT = {
    '.service': 'service', '.socket': 'socket', '.timer': 'timer', '.target': 'target',
    '.mount': 'mount', '.path': 'path', '.slice': 'slice', '.device': 'device',
    '.swap': 'swap', '.automount': 'automount', '.scope': 'scope',
}


def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


def read(path):
    try:
        return open(path, encoding='utf-8', errors='replace').read()
    except OSError:
        return None


def parse_unit_text(text):
    """systemd ini: [Section] + Key=Value, backslash line continuation."""
    sec = None
    out = {}
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        while line.rstrip().endswith('\\') and i + 1 < len(lines):
            i += 1
            line = line.rstrip()[:-1] + ' ' + lines[i].strip()
        i += 1
        s = line.strip()
        if not s or s[0] in '#;':
            continue
        m = re.match(r'^\[(.+)\]$', s)
        if m:
            sec = m.group(1)
            out.setdefault(sec, {})
            continue
        if '=' in s and sec is not None:
            k, v = s.split('=', 1)
            k, v = k.strip(), v.strip()
            out[sec].setdefault(k, []).append(v)
    return out


def _split(vals):
    out = []
    for v in vals or []:
        for tok in re.split(r'[\s]+', v):
            tok = tok.strip()
            if tok:
                out.append(tok)
    return out


def systemd_records(fam, units_root, snap_name):
    """Walk a systemd unit tree (vendor dirs + /etc overrides) and build records."""
    # enablement from the /etc symlink farm
    enabled_by = {}
    masked = set()
    aliases = {}
    etcsys = os.path.join(units_root, 'etc', 'systemd', 'system')
    if os.path.isdir(etcsys):
        for name in sorted(os.listdir(etcsys)):
            full = os.path.join(etcsys, name)
            if os.path.islink(full):
                tgt = os.readlink(full)
                if tgt in ('/dev/null', 'dev/null'):
                    masked.add(name)
                else:
                    aliases.setdefault(name, tgt)
        for d in sorted(os.listdir(etcsys)):
            dd = os.path.join(etcsys, d)
            if not os.path.isdir(dd) or not d.endswith(('.wants', '.requires')):
                continue
            for link in sorted(os.listdir(dd)):
                enabled_by.setdefault(link, []).append(d)

    dirs = []
    for rel in ('usr/lib/systemd/system', 'lib/systemd/system', 'etc/systemd/system',
                'usr/local/lib/systemd/system', 'run/systemd/system'):
        p = os.path.join(units_root, rel)
        if os.path.isdir(p):
            dirs.append((rel, p))
    recs = []
    seen = set()
    for rel, p in dirs:
        for name in sorted(os.listdir(p)):
            ext = os.path.splitext(name)[1]
            if ext not in UNIT_EXT:
                continue
            full = os.path.join(p, name)
            if os.path.isdir(full) and not os.path.islink(full):
                continue          # *.service.d drop-in dir
            text = None
            if os.path.islink(full):
                tgt = os.readlink(full)
                if tgt in ('/dev/null', '/etc/...'):  # masked placeholder
                    pass
                cand = tgt if os.path.isabs(tgt) else os.path.normpath(os.path.join(p, tgt))
                if cand in ('/dev/null', 'dev/null'):
                    text = None
                else:
                    real = os.path.join(units_root, cand.lstrip('/')) if os.path.isabs(cand) else cand
                    if os.path.isfile(real):
                        text = read(real)
                if text is None and ext in UNIT_EXT and rel == 'etc/systemd/system':
                    # /etc alias symlink or mask: fall through to the vendor file record
                    continue
            else:
                text = read(full)
            if text is None:
                continue
            u = parse_unit_text(text)
            unit = u.get('Unit', {})
            svc = u.get('Service', {})
            inst = u.get('Install', {})
            key = name
            template = '@' in name.split('.')[0] and '@.' in name
            rec = {
                'service_id': '%s/systemd/%s' % (fam, name),
                'family': fam, 'manager': 'systemd', 'kind': UNIT_EXT[ext], 'name': name,
                'description': (unit.get('Description') or [''])[0],
                'exec': [v for v in (svc.get('ExecStart') or [])],
                'type': (svc.get('Type') or [None])[0],
                'user': (svc.get('User') or [None])[0],
                'after': _split(unit.get('After')), 'before': _split(unit.get('Before')),
                'requires': _split(unit.get('Requires')), 'wants': _split(unit.get('Wants')),
                'binds_to': _split(unit.get('BindsTo')), 'part_of': _split(unit.get('PartOf')),
                'conflicts': _split(unit.get('Conflicts')),
                'install': {
                    'wanted_by': _split(inst.get('WantedBy')), 'required_by': _split(inst.get('RequiredBy')),
                    'alias': _split(inst.get('Alias')), 'also': _split(inst.get('Also')),
                },
                'enablement': 'unknown', 'enabled_by': enabled_by.get(name, []),
                'masked': name in masked, 'template': bool(template),
                'runlevels': [], 'files': ['/%s/%s' % (rel, name)],
                'provenance': {'dir': rel, 'sha256': hashlib.sha256(text.encode()).hexdigest(),
                               'bytes': len(text.encode()), 'snapshot': snap_name},
            }
            # enablement: masked > enabled (symlink in a .wants/.requires) > static/disabled
            if rec['masked']:
                rec['enablement'] = 'masked'
            elif rec['enabled_by']:
                rec['enablement'] = 'enabled'
            elif rec['install']['wanted_by'] or rec['install']['required_by']:
                rec['enablement'] = 'disabled'
            elif rec['install']['also'] or rec['install']['alias']:
                rec['enablement'] = 'indirect'
            else:
                rec['enablement'] = 'static'
            if name in aliases:
                rec['alias_of'] = aliases[name]
            if key in seen:
                continue
            seen.add(key)
            recs.append(rec)
    return recs


def launchd_records(fam, units_root, snap_name):
    recs = []
    roots = [('System/Library/LaunchDaemons', 'daemon'), ('System/Library/LaunchAgents', 'agent'),
             ('Library/LaunchDaemons', 'daemon'), ('Library/LaunchAgents', 'agent'),
             ('Users', 'agent')]
    dirs = []
    for rel, kind in roots:
        p = os.path.join(units_root, rel)
        if os.path.isdir(p):
            dirs.append((rel, p, kind))
    # ~/Library/LaunchAgents ended up under units/Users/<user>/Library/LaunchAgents
    for rel, p, kind in list(dirs):
        if rel == 'Users':
            for user in sorted(os.listdir(p)):
                up = os.path.join(p, user, 'Library', 'LaunchAgents')
                if os.path.isdir(up):
                    dirs.append(('%s/%s/Library/LaunchAgents' % (rel, user), up, 'agent'))
    for rel, p, kind in dirs:
        for name in sorted(os.listdir(p)):
            if not name.endswith('.plist'):
                continue
            fp = os.path.join(p, name)
            try:
                with open(fp, 'rb') as f:
                    pl = plistlib.load(f)
            except Exception:  # noqa: BLE001  (binary plist that is not readable)
                try:
                    pl = plistlib.loads(read(fp).encode())
                except Exception:
                    continue
            if not isinstance(pl, dict):
                continue
            args = pl.get('ProgramArguments') or ([pl['Program']] if pl.get('Program') else [])
            recs.append({
                'service_id': '%s/launchd/%s' % (fam, pl.get('Label') or name[:-6]),
                'family': fam, 'manager': 'launchd', 'kind': kind,
                'name': name[:-6], 'label': pl.get('Label'),
                'description': pl.get('Comment') or pl.get('Description') or '',
                'exec': [str(a) for a in args],
                'type': None, 'user': pl.get('UserName'),
                'after': pl.get('KeepAlive') if isinstance(pl.get('KeepAlive'), list) else [],
                'before': [], 'requires': [], 'wants': [],
                'binds_to': [], 'part_of': [], 'conflicts': [],
                'install': {}, 'runlevels': [],
                'keep_alive': pl.get('KeepAlive'), 'run_at_load': pl.get('RunAtLoad'),
                'start_interval': pl.get('StartInterval'),
                'start_calendar': pl.get('StartCalendarInterval'),
                'disabled': pl.get('Disabled'), 'mach_services': sorted((pl.get('MachServices') or {}).keys())[:32],
                'enablement': 'disabled' if pl.get('Disabled') else ('static' if pl.get('RunAtLoad') else 'unknown'),
                'enabled_by': [], 'masked': False, 'template': False,
                'files': ['/%s/%s' % (rel, name)],
                'provenance': {'dir': rel, 'sha256': sha256(fp), 'bytes': os.path.getsize(fp),
                               'snapshot': snap_name},
            })
    return recs


def openrc_records(fam, units_root, snap_name):
    recs = []
    initd = os.path.join(units_root, 'etc', 'init.d')
    runlevels = {}
    rl_root = os.path.join(units_root, 'etc', 'runlevels')
    if os.path.isdir(rl_root):
        for rl in sorted(os.listdir(rl_root)):
            d = os.path.join(rl_root, rl)
            if os.path.isdir(d):
                for name in sorted(os.listdir(d)):
                    runlevels.setdefault(name, []).append(rl)
    if os.path.isdir(initd):
        for name in sorted(os.listdir(initd)):
            fp = os.path.join(initd, name)
            if not os.path.isfile(fp):
                continue
            text = read(fp) or ''
            desc = ''
            m = re.search(r'^#\s*description:\s*(.+)$', text, re.M)
            if m:
                desc = m.group(1).strip()
            m2 = re.search(r'^description=["\']?([^"\'\n]+)', text, re.M)
            if not desc and m2:
                desc = m2.group(1).strip()
            cmd = re.search(r'^command=["\']?([^"\'\n]+)', text, re.M)
            cargs = re.search(r'^command_args=["\']?([^"\'\n]+)', text, re.M)
            deps = re.search(r'^\s*depend\(\)\s*\{(.*?)^\s*\}', text, re.M | re.S)
            need = []
            after = []
            if deps:
                need = re.findall(r'need\s+([^\n]+)', deps.group(1))
                after = re.findall(r'after\s+([^\n]+)', deps.group(1))
            ex = []
            if cmd:
                ex.append(' '.join([cmd.group(1)] + ([cargs.group(1)] if cargs else [])))
            recs.append({
                'service_id': '%s/openrc/%s' % (fam, name),
                'family': fam, 'manager': 'openrc', 'kind': 'init', 'name': name,
                'description': desc, 'exec': ex, 'type': None, 'user': None,
                'after': [t for line in after for t in line.split()],
                'before': [], 'requires': [t for line in need for t in line.split()],
                'wants': [], 'binds_to': [], 'part_of': [], 'conflicts': [],
                'install': {}, 'runlevels': runlevels.get(name, []),
                'enablement': 'enabled' if runlevels.get(name) else 'disabled',
                'enabled_by': runlevels.get(name, []), 'masked': False, 'template': False,
                'files': ['/etc/init.d/%s' % name],
                'provenance': {'dir': 'etc/init.d', 'sha256': hashlib.sha256(text.encode()).hexdigest(),
                               'bytes': len(text.encode()), 'snapshot': snap_name},
            })
    return recs


CRON_RE = re.compile(r'^\s*([^#\s]\S*(?:\s+\S+){4,5})\s+(\S+)\s+(.*)$')


def cron_records(fam, snap, snap_name):
    """Records from /etc/crontab + /etc/cron.d/* + /etc/cron.<period>/* names."""
    recs = []
    out = []
    root = os.path.join(snap, 'raw')
    cands = []
    if os.path.isdir(os.path.join(root, 'cron')):
        for n in sorted(os.listdir(os.path.join(root, 'cron'))):
            if n in ('crontab',) or n.startswith('cron.'):
                cands.append(os.path.join(root, 'cron', n))
    tf = os.path.join(root, 'units', 'units.tar')
    # cron.d lives inside the snapshot tree after organize extraction
    for rel in ('etc/crontab', 'etc/crontab.d'):
        p = os.path.join(snap, rel)
        if os.path.isfile(p):
            cands.append(p)
    d = os.path.join(snap, 'etc', 'cron.d')
    if os.path.isdir(d):
        cands += [os.path.join(d, n) for n in sorted(os.listdir(d))]
    d2 = os.path.join(snap, 'units', 'etc', 'cron.d')
    if os.path.isdir(d2):
        cands += [os.path.join(d2, n) for n in sorted(os.listdir(d2))]
    p2 = os.path.join(snap, 'units', 'etc', 'crontab')
    if os.path.isfile(p2):
        cands.append(p2)
    for p in cands:
        if not os.path.isfile(p):
            continue
        text = read(p) or ''
        n = 0
        for i, line in enumerate(text.splitlines(), 1):
            if not line.strip() or line.lstrip().startswith('#') or '=' in line.split()[0]:
                continue
            parts = line.split()
            if len(parts) < 6:
                continue
            sched = ' '.join(parts[:5])
            user = parts[5]
            cmd = ' '.join(parts[6:]) if len(parts) > 6 else ''
            n += 1
            out.append({
                'service_id': '%s/cron/%s:%d' % (fam, os.path.relpath(p, snap), i),
                'family': fam, 'manager': 'cron', 'kind': 'cron_job', 'name': os.path.basename(p),
                'description': '', 'exec': [cmd], 'type': None, 'user': user,
                'schedule': sched, 'after': [], 'before': [], 'requires': [], 'wants': [],
                'binds_to': [], 'part_of': [], 'conflicts': [], 'install': {},
                'runlevels': [], 'enablement': 'unknown', 'enabled_by': [], 'masked': False,
                'template': False, 'files': ['/' + os.path.relpath(p, snap)],
                'provenance': {'dir': 'etc/cron', 'sha256': hashlib.sha256(text.encode()).hexdigest(),
                               'bytes': len(text.encode()), 'snapshot': snap_name},
            })
        recs.append({'file': '/' + os.path.relpath(p, snap), 'jobs': n})
    return out


def build(snap):
    fam = (read(os.path.join(snap, 'raw', 'meta', 'family.txt')) or 'unknown').strip()
    snap_name = os.path.basename(os.path.normpath(snap))
    units_root = os.path.join(snap, 'units')
    recs = []
    recs += systemd_records(fam, units_root, snap_name)
    recs += launchd_records(fam, units_root, snap_name)
    recs += openrc_records(fam, units_root, snap_name)
    recs += cron_records(fam, snap, snap_name)
    return fam, recs


def counts(recs):
    c = {'total': len(recs), 'by_manager': {}, 'by_kind': {}, 'enablement': {},
         'with_description': 0, 'with_exec': 0}
    for r in recs:
        c['by_manager'][r['manager']] = c['by_manager'].get(r['manager'], 0) + 1
        c['by_kind'][r['kind']] = c['by_kind'].get(r['kind'], 0) + 1
        c['enablement'][r['enablement']] = c['enablement'].get(r['enablement'], 0) + 1
        c['with_description'] += 1 if r['description'] else 0
        c['with_exec'] += 1 if r['exec'] else 0
    c['desc_pct'] = round(100.0 * c['with_description'] / max(1, len(recs)), 1)
    return c


def main():
    snap = sys.argv[1].rstrip('/')
    fam, recs = build(snap)
    if os.path.isdir(os.path.join(snap, 'raw-supp')):
        for r in openrc_records(fam, os.path.join(snap, 'supp', 'units'), os.path.basename(snap)):
            r['supplemental'] = True
            recs.append(r)
    with open(os.path.join(snap, 'services.jsonl'), 'w', encoding='utf-8') as f:
        for r in recs:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')
    c = counts(recs)
    c['family'] = fam
    if '--quiet' not in sys.argv:
        print(json.dumps(c, indent=1))


if __name__ == '__main__':
    main()
