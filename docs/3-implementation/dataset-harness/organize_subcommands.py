#!/usr/bin/env python3
"""Subcommand pass — host side: build probe task lists and organize probe results.

usage:
  organize_subcommands.py --tasks <snapshot-dir> [--depth 1|2]
        -> <snap>/subcommands/tasks_depth<d>.tsv   (name<TAB>path<TAB>sub<TAB>sub2<TAB>fid)
  organize_subcommands.py <snapshot-dir>
        reads  <snap>/raw/sub/<name>/<sub>[/<sub2>]/<fid>.{out,err,rc}
        writes <snap>/programs/<name>/sub/...            (the captured subcommand help)
               <snap>/programs/<name>/sub_candidates_depth2.json
               <snap>/subcommands/subcommands.jsonl
               <snap>/subcommands/probe_stats.json
               <snap>/subcommands/tasks_depth2.tsv      (if depth-2 candidates exist)

Depth-2 rule (protocol §4 step 4, owner decision "not capped, depth 2 where a list is visible"):
a depth-1 subcommand's help becomes a depth-2 node source only when that help output itself
contains a command list with >= 2 candidates (heading / comma-run block), i.e. a real
sub-subcommand table is visible. Every extracted candidate is then probed (no per-program cap).
"""
import hashlib, json, os, re, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import extract_subcommands as E   # tolerant candidate parser (shared)

FORMS = {'1': '--help', '2': '-h', '3': 'help <sub>', '4': '<sub> help'}
# Subcommand pass deny list = R-PROG-10 (in_container.sh) + two multicall applets that signal processes:
#   killall5 (SIGTERM to every process in the session) and linuxrc (busybox init alias; it halted the
#   probe shell). A denied program OR a denied subcommand token is never executed.
DENY = (' rm rmdir dd mkfs mkfs.ext4 shutdown reboot halt poweroff kill killall killall5 pkill su sudo login '
        'passwd chpasswd useradd userdel groupadd groupdel vipw visudo mount umount fdisk parted '
        'swapon swapoff modprobe insmod lsmod init telinit linuxrc systemctl service crontab at batch chmod '
        'chown setfacl restorecon semanage sestatus update-alternatives dpkg-reconfigure apt-get apt '
        'dnf yum zypper pacman apk emerge portage ninja iptables nft sysctl').split()
DENYSET = set(DENY)


def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


def program_paths(snap):
    """name -> probed path (names_firstpath.tsv from the phase-1 harvest), fallback meta.json."""
    out = {}
    nf = os.path.join(snap, 'raw', 'names_firstpath.tsv')
    if os.path.exists(nf):
        for line in open(nf, encoding='utf-8', errors='replace'):
            parts = line.rstrip('\n').split('\t')
            if len(parts) == 2:
                out[parts[0]] = parts[1]
    for name in os.listdir(os.path.join(snap, 'programs')):
        if name in out:
            continue
        mj = os.path.join(snap, 'programs', name, 'meta.json')
        if os.path.exists(mj):
            try:
                rec = json.load(open(mj))
                if rec.get('paths'):
                    out[name] = rec['paths'][0]
            except Exception:
                pass
    return out


def build_tasks(snap, depth=1):
    candir = os.path.join(snap, 'subcommands')
    paths = program_paths(snap)
    tasks = []
    if depth == 1:
        src = os.path.join(candir, 'candidates.tsv')
        if not os.path.exists(src):
            print('no candidates.tsv; run extract_subcommands.py first', file=sys.stderr)
            return 0
        for line in open(src, encoding='utf-8'):
            parts = line.rstrip('\n').split('\t')
            if len(parts) < 2:
                continue
            name, sub = parts[0], parts[1]
            path = paths.get(name)
            if not path or name in DENYSET or sub in DENYSET:
                continue
            for fid in FORMS:
                tasks.append('\t'.join([name, path, sub, '-', fid]))
        out = os.path.join(candir, 'tasks_depth1.tsv')
    else:
        src = os.path.join(candir, 'tasks_depth2.tsv')
        if not os.path.exists(src):
            return 0
        out = src
        n = sum(1 for _ in open(src))
        print('depth-2 tasks already built:', n)
        return n
    os.makedirs(candir, exist_ok=True)
    with open(out, 'w', encoding='utf-8') as f:
        f.write('\n'.join(tasks) + ('\n' if tasks else ''))
    print('tasks_depth%d: %d' % (depth, len(tasks)))
    return len(tasks)


def read_rc(p):
    try:
        t = open(p, encoding='utf-8', errors='replace').read().strip()
    except OSError:
        return None, ''
    parts = t.split(' ', 1)
    try:
        rc = int(parts[0])
    except ValueError:
        rc = None
    return rc, (parts[1] if len(parts) > 1 else '')


def classify_helplike(text):
    """Shape-based help classification (protocol §4 step 4: by shape and stream, not exit code)."""
    if not text or not text.strip():
        return False
    lines = [l for l in text.split('\n') if l.strip()]
    if len(lines) < 2:
        return False
    if re.search(r'^\s*usage\b|\busage:\s', text, re.I | re.M):
        return True
    opts = sum(1 for l in lines if re.match(r'^\s+(-\w|--[a-z])', l))
    if opts >= 2:
        return True
    if re.search(r'(?i)\bcommands?\b|\bsubcommands?\b|\boptions?\b', text) and len(lines) >= 3:
        return True
    return False


def make_rec(snap, name, path_parts, depth, d, fid, forms):
    """One record per probed form: the richer stream (stdout, else stderr) is the text."""
    rcp = os.path.join(d, '%s.rc' % fid)
    if not os.path.exists(rcp):
        return None
    rc, argv = read_rc(rcp)
    outp = os.path.join(d, '%s.out' % fid)
    errp = os.path.join(d, '%s.err' % fid)
    out_b = os.path.getsize(outp) if os.path.exists(outp) else 0
    err_b = os.path.getsize(errp) if os.path.exists(errp) else 0
    main = outp if out_b else errp
    stream = 'out' if out_b else ('err' if err_b else 'none')
    data = b''
    if os.path.exists(main):
        with open(main, 'rb') as fh:
            data = fh.read(262144)
    txt = data.decode('utf-8', 'replace')
    return {
        'program': name, 'path': list(path_parts), 'depth': depth,
        'form': forms.get(fid, fid), 'form_id': fid, 'argv': argv, 'rc': rc,
        'bytes': out_b + err_b, 'bytes_out': out_b, 'bytes_err': err_b,
        'sha256': hashlib.sha256(data).hexdigest() if data else None,
        'text_file': os.path.relpath(main, snap) if os.path.exists(main) else None,
        'stream': stream, 'help_like': classify_helplike(txt),
        'truncated': max(out_b, err_b) >= 262144,
    }


def organize(snap):
    progs = os.path.join(snap, 'programs')
    rawsub = os.path.join(snap, 'raw', 'sub')
    candir = os.path.join(snap, 'subcommands')
    records = []
    depth2_cands = {}
    # depth-1 candidate names per program: a "depth-2" list that merely repeats the program's own
    # top-level command table (systemd tools print the full help for any subcommand option, busybox
    # `busybox busybox --help` prints the applet list again) is not a sub-subcommand list -> drop it
    d1_names = {}
    for name in os.listdir(progs):
        f = os.path.join(progs, name, 'sub_candidates.json')
        if os.path.exists(f):
            try:
                d1_names[name] = {c['name'] for c in json.load(open(f)).get('candidates', [])}
            except Exception:
                pass
    forms_file = os.path.join(candir, 'sub_forms.txt')
    forms = dict(FORMS)
    if os.path.exists(os.path.join(rawsub, 'forms.txt')):
        for line in open(os.path.join(rawsub, 'forms.txt')):
            k, _, v = line.strip().partition(' ')
            forms[k] = v
    if not os.path.isdir(rawsub):
        print('no raw/sub — nothing to organize')
        return
    names = sorted(d for d in os.listdir(rawsub) if os.path.isdir(os.path.join(rawsub, d)))
    for name in names:
        src = os.path.join(rawsub, name)
        dst = os.path.join(progs, name, 'sub')
        os.makedirs(dst, exist_ok=True)
        for root, dirs, files in os.walk(src):
            rel = os.path.relpath(root, src)
            tdir = dst if rel == '.' else os.path.join(dst, rel)
            os.makedirs(tdir, exist_ok=True)
            for f in files:
                shutil.copyfile(os.path.join(root, f), os.path.join(tdir, f))
        # depth 1 nodes
        for sub in sorted(x for x in os.listdir(src) if os.path.isdir(os.path.join(src, x))):
            sd = os.path.join(src, sub)
            texts = []
            for fid in sorted(forms):
                rec = make_rec(snap, name, [sub], 1, sd, fid, forms)
                if rec is None:
                    continue
                records.append(rec)
                if rec['text_file'] and rec['stream'] in ('out', 'err'):
                    with open(os.path.join(snap, rec['text_file']), 'rb') as fh:
                        texts.append(fh.read(262144).decode('utf-8', 'replace'))
            # depth-2 candidates from this sub's help output
            cands = {}
            for t in texts:
                for tok, srcd in E.extract(t, 'sub-help'):
                    cands.setdefault(tok, srcd)
            cands.pop('help', None)
            cands = {k: v for k, v in cands.items() if k not in DENYSET}
            siblings = d1_names.get(name, set()) | {sub}
            listy = {k: v for k, v in cands.items()
                     if ('comma' in v or v.startswith('heading')) and k not in siblings}
            if len(listy) >= 2:
                depth2_cands['%s\t%s' % (name, sub)] = {
                    'program': name, 'path': [sub],
                    'candidates': [{'name': k, 'source': v, 'depth': 2} for k, v in sorted(listy.items())]}
            # depth-2 nodes already probed
            for sub2 in sorted(x for x in os.listdir(sd) if os.path.isdir(os.path.join(sd, x))):
                s2 = os.path.join(sd, sub2)
                for fid in sorted(forms):
                    rec = make_rec(snap, name, [sub, sub2], 2, s2, fid, forms)
                    if rec is not None:
                        records.append(rec)
        # per-program depth-2 candidate file
        d2 = {k: v for k, v in depth2_cands.items()
              if k.split('\t')[0] == name}
        if d2:
            with open(os.path.join(progs, name, 'sub_candidates_depth2.json'), 'w', encoding='utf-8') as f:
                json.dump({'program': name,
                           'nodes': [{'path': [k.split('\t')[1]], 'candidates': v['candidates']}
                                     for k, v in sorted(d2.items())]}, f, indent=1)

    records.sort(key=lambda r: (r['program'], r['depth'], r['path'], r['form_id']))
    for r in records:
        # text_file points at the organized copy (programs/<name>/sub/...), not raw/sub
        if r['text_file']:
            r['raw_text_file'] = r['text_file']
            r['text_file'] = 'programs/%s/sub/%s/%s' % (r['program'], '/'.join(r['path']),
                                                       os.path.basename(r['text_file']))
    with open(os.path.join(candir, 'subcommands.jsonl'), 'w', encoding='utf-8') as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')

    # depth-2 task list (only for nodes not yet probed at depth 2)
    paths = program_paths(snap)
    tasks = []
    done = {(r['program'], tuple(r['path'])) for r in records if r['depth'] == 2}
    for key, rec in sorted(depth2_cands.items()):
        name, sub = key.split('\t')
        path = paths.get(name)
        if not path:
            continue
        for c in rec['candidates']:
            if (name, (sub, c['name'])) in done or c['name'] in DENYSET:
                continue
            for fid in FORMS:
                tasks.append('\t'.join([name, path, sub, c['name'], fid]))
    t2 = os.path.join(candir, 'tasks_depth2.tsv')
    with open(t2, 'w', encoding='utf-8') as f:
        f.write('\n'.join(tasks) + ('\n' if tasks else ''))

    # stats
    d1 = [r for r in records if r['depth'] == 1]
    d2r = [r for r in records if r['depth'] == 2]
    stats = {
        'records': len(records),
        'probes_depth1': len(d1), 'probes_depth2': len(d2r),
        'nodes_depth1': len({(r['program'], tuple(r['path'])) for r in d1}),
        'nodes_depth2': len({(r['program'], tuple(r['path'])) for r in d2r}),
        'programs_probed': len({r['program'] for r in records}),
        'help_like_depth1': sum(1 for r in d1 if r['help_like']),
        'help_like_depth2': sum(1 for r in d2r if r['help_like']),
        'nodes_depth1_with_any_help_like': len({(r['program'], tuple(r['path'])) for r in d1 if r['help_like']}),
        'nodes_depth2_with_any_help_like': len({(r['program'], tuple(r['path'])) for r in d2r if r['help_like']}),
        'timeouts': sum(1 for r in records if r['rc'] == 124),
        'empty_all_streams': sum(1 for r in records if not r['bytes']),
        'truncated': sum(1 for r in records if r['truncated']),
        'depth2_nodes_with_candidates': len(depth2_cands),
        'depth2_candidates': sum(len(v['candidates']) for v in depth2_cands.values()),
        'depth2_tasks_pending': len(tasks),
    }
    with open(os.path.join(candir, 'probe_stats.json'), 'w', encoding='utf-8') as f:
        json.dump(stats, f, indent=1)
    print(json.dumps(stats, indent=1))


if __name__ == '__main__':
    a = sys.argv[1:]
    if a and a[0] == '--tasks':
        snap = a[1]
        depth = int(a[a.index('--depth') + 1]) if '--depth' in a else 1
        build_tasks(snap, depth)
    else:
        organize(a[0].rstrip('/'))
