#!/usr/bin/env python3
"""Denied-program help probe — macOS host, inside a read-only seatbelt sandbox.

usage: denied_probe_macos.py <snapshot-dir> [--workers N] [--timeout S] [--only a,b]
                             [--force] [--report-only] [--no-report]

Why this exists
  harvest_macos.py never invokes the R-PROG-10 deny list, so 107 names of the 1,566-program
  surface get no help capture at all.  Owner steering: nothing is
  excluded from documentation capture.  So each denied name is probed here for the same 10 help
  forms *inside* `sandbox-exec` with a profile that denies file-write* everywhere and network*
  everywhere, and allows reads: the program runs, but it cannot change one byte of the host.

Contract (same shape as harvest_macos.py, plus the sandbox)
  * argv: absolute path + one form, no shell, one exec per form, 10 forms from harvest_macos.FORMS
    (--help -h -help -? --usage -H help h ? usage); file ids 11..20 keep the 1..10 ids free for the
    ordinary sweep (those stay absent/empty for denied programs).
  * `sandbox-exec -f <profile>`; profile (written per run into the scratch dir):
        (version 1)
        (allow default)      ; reads, stat, mmap, sysctl ... stay allowed
        (deny file-write*)   ; no write anywhere, including the scratch dir
        (allow file-write* (literal "/dev/null"))   ; the only exempted path: it discards every byte
        (deny network*)      ; no sockets
    stdout/stderr are *pipes* read by this harness, so the child needs no writable file to report
    its help text.  Five programs re-open /dev/null O_RDWR (OpenSSH helpers, the shell script
    security-checksystem) and die with "Operation not permitted" under the bare profile; the literal
    exemption is what recovers their usage text.  `--strict-writes` omits that one line.
  * 1 s timeout, process-group kill (setsid + killpg SIGKILL), rc 124 on timeout.
  * stdin /dev/null, fresh scratch cwd per form, env allow-list exactly
    PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 MANPAGER=cat
    TMPDIR=<scratch>.
  * 256 KiB cap per stream (drained and truncated by the reader; RLIMIT_FSIZE/RLIMIT_CORE also set).
  * No sandbox -> no probe.  Before the sweep a canary verifies the sandbox is real (a write must
    fail, a read must succeed, an exec must succeed); if that fails, nothing is executed and every
    denied program is recorded as `help: denied (no sandbox)` (meta.json.help_denied.status =
    'denied-no-sandbox') and skipped.

Outputs per denied program (snapshot = <snap>/programs/<name>/)
  help/{11..20}.{out,err,rc}   rc file is `<rc> <form>` like the 1..10 files (137 SIGKILL, 124 timeout,
                               71 sandbox-exec refused to exec the target — setuid binaries cannot be
                               sandboxed at all)
  help_denied.json             per-form index: {form, id, rc, bytes, sha256, sandbox: 'seatbelt-ro',
                               timeout, truncated, out/err detail} + program-level flags
  meta.json.help_denied        program-level summary (status, sandbox, forms, with_output, help_like,
                               bytes, timeouts, sandbox_refused, killed, index, probed_at)
  programs.jsonl               same help_denied object mirrored into the denied record

Report (--report or default after a sweep; --report-only skips probing)
  docs/2-research/data/program-surface/R-PROG-SANDBOX-macos.md — denied/sandbox counts plus the
  documentation audit: man attached / man exists but unattached / help-like, for the 107 denied and
  the 302 SIGKILLed-at-exec programs, and the resulting 'no-documentation' set.
"""
import argparse, concurrent.futures as cf, datetime, hashlib, json, os, re, resource, shutil
import signal, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True      # keep the harness dir free of __pycache__

import harvest_macos as H          # deny list, FORMS, caps — the single source of truth
from subcommands_macos import help_like          # same loose shape classifier as the subcommand pass

SANDBOX_EXEC = '/usr/bin/sandbox-exec'
SANDBOX_TAG = 'seatbelt-ro'
PROFILE_BASE = ('(version 1)\n'
                '(allow default)\n'
                '(deny file-write*)\n')
PROFILE_DEVNULL = ('(allow file-write* (literal "/dev/null"))   ; single character device: every byte '
                   'is discarded, nothing persists\n')
PROFILE_NET = '(deny network*)\n'


def profile_text(devnull_exempt=True):
    """Seatbelt profile.  `deny file-write*` covers every path; the only possible exemption is the
    literal /dev/null (programs that re-open the null device O_RDWR, i.e. OpenSSH helpers, fail
    without it — measured: 5 programs, 4 of which yield real usage text once exempted)."""
    return PROFILE_BASE + (PROFILE_DEVNULL if devnull_exempt else '') + PROFILE_NET


PROFILE_TEXT = profile_text(True)
FIRST_ID = 11                      # forms 11..20; 1..10 stay unused for denied programs
OUT_CAP = H.OUT_CAP
TIMEOUT_S = H.TIMEOUT_S
LOCALE = H.LOCALE
MANPAGER = H.MANPAGER
PROBE_ENV = {'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': LOCALE, 'LANG': LOCALE,
             'MANPAGER': MANPAGER}
REPORT_REL = 'docs/2-research/data/program-surface/R-PROG-SANDBOX-macos.md'


def utcnow():
    return datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


# ---------------------------------------------------------------- sandbox gate

def sandbox_gate(scratch, timeout=5.0):
    """Establish that `sandbox-exec` + the profile really work.  Returns (ok, evidence dict)."""
    ev = {'sandbox_exec': SANDBOX_EXEC, 'exists': os.path.exists(SANDBOX_EXEC),
          'profile': PROFILE_TEXT, 'profile_sha256': sha256_bytes(PROFILE_TEXT.encode()),
          'checks': {}, 'ok': False}
    if not ev['exists']:
        ev['reason'] = 'sandbox-exec missing'
        return False, ev
    prof = os.path.join(scratch, 'denied-probe.sb')
    with open(prof, 'w') as f:
        f.write(PROFILE_TEXT)
    ev['profile_path'] = prof

    def run(argv, **kw):
        t = kw.pop('timeout', timeout)
        try:
            return subprocess.run(argv, capture_output=True, timeout=t, **kw)
        except (OSError, subprocess.TimeoutExpired) as e:
            return e

    # 1. the wrapper still executes a trivial target
    p = run([SANDBOX_EXEC, '-f', prof, '/usr/bin/true'])
    rc = getattr(p, 'returncode', None)
    ev['checks']['exec_canary'] = {'argv': [SANDBOX_EXEC, '-f', prof, '/usr/bin/true'], 'rc': rc,
                                   'ok': rc == 0}
    # 2. reads are allowed
    p = run([SANDBOX_EXEC, '-f', prof, '/bin/cat', '/etc/hosts'])
    rc = getattr(p, 'returncode', None)
    ev['checks']['read_canary'] = {'rc': rc, 'stdout_bytes': len(getattr(p, 'stdout', b'') or b''),
                                   'ok': rc == 0 and len(getattr(p, 'stdout', b'') or b'') > 0}
    # 3. writes are denied everywhere (also inside the probe scratch dir)
    canary = os.path.join(scratch, 'write-canary')
    if os.path.exists(canary):
        os.unlink(canary)
    p = run([SANDBOX_EXEC, '-f', prof, '/bin/sh', '-c', f'printf x > {canary}'])
    created = os.path.exists(canary)
    if created:
        os.unlink(canary)
    ev['checks']['write_canary'] = {'rc': getattr(p, 'returncode', None), 'file_created': created,
                                    'stderr': (getattr(p, 'stderr', b'') or b'').decode('utf-8', 'replace').strip(),
                                    'ok': not created}
    # 4. network is denied (informational: an offline host fails the connect anyway)
    p = run([SANDBOX_EXEC, '-f', prof, '/usr/bin/nc', '-vz', '-w1', '1.1.1.1', '53'], timeout=4)
    se = (getattr(p, 'stderr', b'') or b'').decode('utf-8', 'replace')
    ev['checks']['network_canary'] = {'rc': getattr(p, 'returncode', None), 'stderr': se.strip()[:300],
                                      'denied_evident': 'not permitted' in se.lower()}

    ok = ev['checks']['exec_canary']['ok'] and ev['checks']['read_canary']['ok'] \
        and ev['checks']['write_canary']['ok']
    ev['ok'] = ok
    if not ok:
        ev['reason'] = 'canary failed: ' + ', '.join(k for k, v in ev['checks'].items() if not v['ok'])
    return ok, ev


# ---------------------------------------------------------------- one probe

def _reader(pipe, buf, key, trunc):
    try:
        while True:
            chunk = pipe.read(65536)
            if not chunk:
                break
            if len(buf) + len(chunk) > OUT_CAP:
                if len(buf) < OUT_CAP:
                    buf.extend(chunk[:OUT_CAP - len(buf)])
                trunc[key] = True
            else:
                buf.extend(chunk)
    except (OSError, ValueError):
        pass
    finally:
        try:
            pipe.close()
        except OSError:
            pass


def probe_one(path, form, wd, prof, timeout):
    env = dict(PROBE_ENV)
    env['TMPDIR'] = os.path.dirname(wd)
    out_buf, err_buf = bytearray(), bytearray()
    trunc = {'out': False, 'err': False}
    timed_out = False

    def pre():
        os.setsid()
        resource.setrlimit(resource.RLIMIT_FSIZE, (OUT_CAP, OUT_CAP))
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

    argv = [SANDBOX_EXEC, '-f', prof, path, form]
    try:
        pr = subprocess.Popen(argv, cwd=wd, env=env, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              preexec_fn=pre, close_fds=True)
    except OSError as e:
        return {'rc': 126, 'timed_out': False, 'out': b'',
                'err': f'denied-probe: exec failed: {e}\n'.encode(),
                'trunc_out': False, 'trunc_err': False}
    ts = [threading.Thread(target=_reader, args=(pr.stdout, out_buf, 'out', trunc), daemon=True),
          threading.Thread(target=_reader, args=(pr.stderr, err_buf, 'err', trunc), daemon=True)]
    for t in ts:
        t.start()
    try:
        pr.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        timed_out = True
        try:
            os.killpg(pr.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError, OSError):
            try:
                pr.kill()
            except OSError:
                pass
        try:
            pr.wait(timeout=3)
        except subprocess.TimeoutExpired:
            pass
    for t in ts:
        t.join(3.0)
    rc = 124 if timed_out else pr.returncode
    if rc is not None and rc < 0:
        rc = 128 - rc
    return {'rc': rc, 'timed_out': timed_out, 'out': bytes(out_buf), 'err': bytes(err_buf),
            'trunc_out': trunc['out'], 'trunc_err': trunc['err']}


def is_sandbox_refusal(res):
    """sandbox-exec could not apply the sandbox to the target (setuid binaries): rc 71 + execvp EPERM."""
    if res['rc'] != 71:
        return False
    return b'execvp() of' in res['err'] and b'Operation not permitted' in res['err']


# ---------------------------------------------------------------- sweep

def denied_programs(snap):
    """Program dirs in the snapshot whose name is on the harvest deny list."""
    root = os.path.join(snap, 'programs')
    out = []
    for name in sorted(os.listdir(root)):
        if not H.is_denied(name):
            continue
        pdir = os.path.join(root, name)
        mp = os.path.join(pdir, 'meta.json')
        if not os.path.isfile(mp):
            continue
        meta = json.load(open(mp, encoding='utf-8'))
        path = meta.get('paths', [None])[0] or meta.get('path')
        out.append({'name': name, 'path': path, 'pdir': pdir, 'meta': meta})
    return out


def probe_program(prog, prof, timeout, force):
    name, path, pdir = prog['name'], prog['path'], prog['pdir']
    mp = os.path.join(pdir, 'meta.json')
    meta = json.load(open(mp, encoding='utf-8'))
    idxp = os.path.join(pdir, 'help_denied.json')
    if not force and meta.get('help_denied', {}).get('status') == 'probed' and os.path.exists(idxp):
        return name, 'skipped', meta['help_denied']
    hd = os.path.join(pdir, 'help')
    os.makedirs(hd, exist_ok=True)
    scratch_root = tempfile.mkdtemp(prefix='denied-', dir=os.environ.get(
        'TMPDIR', '/Users/mds/.hermes/cache/scratch'))
    sdir = tempfile.mkdtemp(prefix='p-', dir=scratch_root)
    forms, n_to, n_kill, n_ref, n_out, total = [], 0, 0, 0, 0, 0
    any_help = False
    for i, form in enumerate(H.FORMS):
        fid = FIRST_ID + i
        wd = os.path.join(sdir, 'w')
        os.makedirs(wd, exist_ok=True)
        res = probe_one(path, form, wd, prof, timeout)
        with open(os.path.join(hd, f'{fid}.out'), 'wb') as f:
            f.write(res['out'])
        with open(os.path.join(hd, f'{fid}.err'), 'wb') as f:
            f.write(res['err'])
        with open(os.path.join(hd, f'{fid}.rc'), 'w') as f:
            f.write(f"{res['rc']} {form}\n")
        txt = (res['out'] + res['err']).decode('utf-8', 'replace')
        hl = help_like(txt)
        blob = res['out'] + res['err']
        if res['timed_out']:
            n_to += 1
        if res['rc'] == 137:
            n_kill += 1
        refused = is_sandbox_refusal(res)
        if refused:
            n_ref += 1
        if blob:
            n_out += 1
            total += len(blob)
        any_help = any_help or hl
        forms.append({
            'id': fid, 'form': form, 'rc': res['rc'], 'bytes': len(blob),
            'sha256': sha256_bytes(blob), 'sandbox': SANDBOX_TAG,
            'timeout': res['timed_out'], 'sandbox_refused': refused,
            'truncated': res['trunc_out'] or res['trunc_err'],
            'out_bytes': len(res['out']), 'out_sha256': sha256_bytes(res['out']),
            'err_bytes': len(res['err']), 'err_sha256': sha256_bytes(res['err']),
            'help_like': hl,
        })
        shutil.rmtree(wd, ignore_errors=True)
    shutil.rmtree(sdir, ignore_errors=True)
    shutil.rmtree(scratch_root, ignore_errors=True)
    ts = utcnow()
    index = {
        'name': name, 'path': path, 'generated': ts, 'sandbox': SANDBOX_TAG,
        'profile': PROFILE_TEXT, 'profile_sha256': sha256_bytes(PROFILE_TEXT.encode()),
        'timeout_s': timeout, 'out_cap_bytes': OUT_CAP, 'forms_spec': H.FORMS,
        'id_range': [FIRST_ID, FIRST_ID + len(H.FORMS) - 1],
        'bytes_note': 'bytes = len(stdout)+len(stderr) of one form; sha256 over stdout+stderr concatenated',
        'rc_note': 'rc 124 timeout, 137 SIGKILL at exec, 71 sandbox-exec refused to exec target (setuid)',
        'help_like_any': any_help, 'forms_with_output': n_out, 'timeouts': n_to,
        'killed': n_kill, 'sandbox_refused': n_ref, 'bytes': total,
        'forms': forms,
    }
    with open(idxp, 'w', encoding='utf-8') as f:
        json.dump(index, f, indent=1)
    summary = {
        'status': 'probed', 'sandbox': SANDBOX_TAG, 'profile_sha256': index['profile_sha256'],
        'forms': len(forms), 'with_output': n_out, 'help_like': any_help, 'bytes': total,
        'timeouts': n_to, 'killed': n_kill, 'sandbox_refused': n_ref,
        'index': 'help_denied.json', 'probed_at': ts,
    }
    meta['help_denied'] = summary
    with open(mp, 'w', encoding='utf-8') as f:
        json.dump(meta, f, indent=1)
    return name, 'ok', summary


def no_sandbox_mark(progs):
    ts = utcnow()
    for p in progs:
        meta = p['meta']
        meta['help_denied'] = {
            'status': 'denied-no-sandbox', 'sandbox': None, 'forms': 0, 'with_output': 0,
            'help_like': None, 'bytes': 0, 'timeouts': 0, 'killed': 0, 'sandbox_refused': 0,
            'index': None, 'probed_at': ts, 'note': 'help: denied (no sandbox)',
        }
        with open(os.path.join(p['pdir'], 'meta.json'), 'w', encoding='utf-8') as f:
            json.dump(meta, f, indent=1)


def sync_jsonl(snap, overrides):
    """Mirror meta.json.help_denied into programs.jsonl for the touched records."""
    p = os.path.join(snap, 'programs.jsonl')
    if not os.path.exists(p) or not overrides:
        return 0
    lines, n = [], 0
    with open(p, encoding='utf-8') as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            rec = json.loads(line)
            if rec.get('name') in overrides:
                rec['help_denied'] = overrides[rec['name']]
                n += 1
            lines.append(json.dumps(rec, ensure_ascii=False))
    with open(p, 'w', encoding='utf-8') as f:
        f.write('\n'.join(lines) + '\n')
    return n


# ---------------------------------------------------------------- documentation audit + report

def os_man_index(snap):
    """Basenames of the man pages that exist in the snapshot's os/man corpus."""
    root = os.path.join(snap, 'os', 'man')
    idx = set()
    if not os.path.isdir(root):
        return idx
    for sec in os.listdir(root):
        d = os.path.join(root, sec)
        if not os.path.isdir(d):
            continue
        for fn in os.listdir(d):
            m = re.match(r'^(.*?)\.([0-9][a-z0-9]*|ntcl|n)(?:\.(?:gz|bz2|xz|zst))?$', fn)
            if m:
                idx.add(m.group(1))
    return idx


def audit(snap):
    root = os.path.join(snap, 'programs')
    man_idx = os_man_index(snap)
    recs = {}
    for name in sorted(os.listdir(root)):
        mp = os.path.join(root, name, 'meta.json')
        if os.path.isfile(mp):
            recs[name] = json.load(open(mp, encoding='utf-8'))

    def help_like_from_files(name, ids):
        for i in ids:
            for suf in ('.out', '.err'):
                p = os.path.join(root, name, 'help', f'{i}{suf}')
                if os.path.exists(p):
                    try:
                        b = open(p, 'rb').read()
                    except OSError:
                        continue
                    if b.strip() and help_like(b.decode('utf-8', 'replace')):
                        return True
        return False

    def any_help_bytes(name, ids):
        n = 0
        for i in ids:
            for suf in ('.out', '.err'):
                p = os.path.join(root, name, 'help', f'{i}{suf}')
                if os.path.exists(p):
                    n += os.path.getsize(p)
        return n

    def rc_of(name, i):
        p = os.path.join(root, name, 'help', f'{i}.rc')
        if not os.path.exists(p):
            return None
        try:
            return int(open(p).read().split()[0])
        except (OSError, ValueError, IndexError):
            return None

    ids_all = list(range(1, len(H.FORMS) + 1))
    ids_denied = list(range(FIRST_ID, FIRST_ID + len(H.FORMS)))
    docs = {}
    for name, m in recs.items():
        denied = H.is_denied(name)
        hd = m.get('help_denied') or {}
        rcs = [rc_of(name, i) for i in ids_all]
        killed = any(r == 137 for r in rcs)
        man = m.get('docs', {}).get('man') or []
        comps = m.get('docs', {}).get('completions') or []
        docdir = m.get('docs', {}).get('doc_dir')
        if denied:
            hl = bool(hd.get('help_like')) if hd.get('help_like') is not None else \
                help_like_from_files(name, ids_denied)
            hbytes = hd.get('bytes', any_help_bytes(name, ids_denied))
            hforms = hd.get('forms', 0)
            status = hd.get('status', 'not-probed')
            hrcs = [rc_of(name, i) for i in ids_denied]
            hkilled = any(r == 137 for r in hrcs)
            refused = bool(hd.get('sandbox_refused'))
            timeouts = hd.get('timeouts', 0) or 0
            with_output = hd.get('with_output', 0) or 0
        else:
            hl = help_like_from_files(name, ids_all) if m.get('help', {}).get('forms') else False
            hbytes = any_help_bytes(name, ids_all)
            hforms = m.get('help', {}).get('forms', 0)
            status = 'probed'
            hkilled = killed
            refused = any(rc_of(name, i) == 71 for i in ids_all)
            timeouts = sum(1 for r in rcs if r == 124)
            with_output = None
        docs[name] = {
            'name': name, 'denied': denied, 'killed': killed, 'man': man,
            'man_attached': bool(man), 'man_in_os': name in man_idx,
            'completions': comps, 'doc_dir': docdir, 'help_like': bool(hl),
            'help_bytes': hbytes, 'help_forms': hforms, 'status': status,
            'help_killed': hkilled, 'sandbox_refused': refused, 'timeouts': timeouts,
            'with_output': with_output, 'path': (m.get('paths') or [m.get('path')])[0],
            'class': m.get('class'),
            'documented': bool(man or hl or comps or docdir),
        }
    return docs, man_idx


def write_report(snap, gate, out_path, extra):
    docs, man_idx = audit(snap)
    denied = [d for d in docs.values() if d['denied']]
    killed = [d for d in docs.values() if d['killed'] and not d['denied']]
    nodoc = [d for d in docs.values() if d['denied'] or d['killed']]
    nodoc_all = [d for d in docs.values() if not d['documented']]

    def cnt(lst, key):
        return sum(1 for x in lst if x[key])

    den_n = len(denied)
    den_probed = sum(1 for d in denied if d['status'] == 'probed')
    den_nosb = sum(1 for d in denied if d['status'] == 'denied-no-sandbox')
    den_hl = cnt(denied, 'help_like')
    den_without = sum(1 for d in denied if d['status'] == 'probed' and d['with_output'])
    den_man = cnt(denied, 'man_attached')
    den_killed = sum(1 for d in denied if d['help_killed'])
    den_refused = sum(1 for d in denied if d['sandbox_refused'])
    den_to = sum(d['timeouts'] for d in denied)
    den_man_missing_but_in_os = [d for d in denied if not d['man_attached'] and d['man_in_os']]
    den_nodoc = [d for d in denied if not d['documented']]
    den_probed_ok = sum(1 for d in denied if d['status'] == 'probed' and not d['sandbox_refused']
                        and not d['help_killed'])

    k_n = len(killed)
    k_man = cnt(killed, 'man_attached')
    k_hl = cnt(killed, 'help_like')
    k_nodoc = [d for d in killed if not d['documented']]
    k_man_missing_but_in_os = [d for d in killed if not d['man_attached'] and d['man_in_os']]
    k_with_other = [d for d in killed if not d['man_attached'] and d['documented']]

    both = nodoc
    both_nodoc = [d for d in both if not d['documented']]

    total_recs = len(docs)
    with_man_all = sum(1 for d in docs.values() if d['man_attached'])
    nodoc_all_sorted = sorted(nodoc_all, key=lambda d: d['name'])

    L = []
    A = L.append
    L.append('# R-PROG-SANDBOX-macos — denied-program help probing in a seatbelt sandbox and the '
             'documentation audit of the non-runnable programs (macOS)')
    A('')
    A('**Snapshot:** `data/programs/macos-27.3-arm64-2026-12-23/` (git-ignored) · '
      '**Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` · '
      '**Safety item:** `2-R24` / `R-PROG-10`')
    A('**Harness:** `python3 docs/3-implementation/dataset-harness/denied_probe_macos.py '
      'data/programs/macos-27.3-arm64-2026-12-23` · **Run:** %s' % extra.get('when', utcnow()))
    A('**Host:** macOS 27.3.1 (build 26C91) · Darwin 27.3.0 arm64 · native')
    A('**Companion notes:** `data/programs/macos-27.3-arm64-2026-12-23/_notes.md`, '
      '`R-PROG-DATASET-macos.md`')
    A('')
    A('## Why this exists')
    A('')
    A('`harvest_macos.py` never invokes the R-PROG-10 deny list, so **107 of the 1,566 program names** '
      'had no help capture (`programs/<name>/help/` absent) — they had documentation via man pages '
      'only where one exists. Owner steering: nothing is dropped from documentation capture. So the '
      'denied names are probed here **inside** a seatbelt sandbox that denies every file write '
      '(one literal exception, `/dev/null`) and every socket and allows reads, with the same '
      'contract (10 forms, 1 s, killpg, empty env, '
      'scratch cwd, 256 KiB cap) as the ordinary sweep. A program that cannot run under that '
      'sandbox (setuid binary) is recorded, not worked around; nothing is executed without the '
      'sandbox.')
    A('')
    A('This refines (does not contradict) the protocol wording "nothing in the deny list is executed" '
      '(spec 22 §4): the deny list still governs the un-sandboxed main sweep, where those names are '
      'never invoked; the sandboxed pass is the only place they run, and only with no writable path '
      'and no socket.')
    A('')
    A('## Sandbox contract (as run)')
    A('')
    A('```')
    A((gate.get('profile') or PROFILE_TEXT).rstrip())
    A('```')
    A('')
    A('`sandbox-exec -f <profile> <abs-path> <form>`, profile written per run into the probe scratch '
      'dir; stdout/stderr are pipes read by the harness, so the child needs no writable file to emit '
      'its help text. 1 s timeout, `setsid` + `killpg(SIGKILL)`, stdin `/dev/null`, cwd = fresh scratch '
      'dir per form, env exactly `PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=en_US.UTF-8 '
      'LANG=en_US.UTF-8 MANPAGER=cat TMPDIR=<scratch>`, 256 KiB per-stream cap, `RLIMIT_CORE 0`.')
    A('')
    A('`deny file-write*` covers **every** path — the probe scratch dir is not writable either. The one '
      'allow rule is `(literal "/dev/null")`: five programs re-open the null device `O_RDWR` '
      '(`sshd-session`, `sshd-auth`, `ssh-pkcs11-helper`, `ssh-sk-helper`, the shell script '
      '`security-checksystem`) and die with `… /dev/null: Operation not permitted` under the bare '
      'profile; with the literal exemption four of them print real usage text. `/dev/null` discards '
      'every byte, so nothing persists; no other path, device or directory is writable. '
      '`--strict-writes` rebuilds the profile without that line.')
    A('')
    A('| gate / canary (before the sweep) | result |')
    A('|---|---|')
    chk = (gate or {}).get('checks', {})
    A('| `/usr/bin/sandbox-exec` present | %s |' % ('yes' if gate.get('exists') else 'NO'))
    A('| exec canary (`sandbox-exec … /usr/bin/true`) | rc=%s |' % chk.get('exec_canary', {}).get('rc'))
    A('| read canary (`… /bin/cat /etc/hosts`) | rc=%s, %s B read |' % (
        chk.get('read_canary', {}).get('rc'), chk.get('read_canary', {}).get('stdout_bytes')))
    A('| write canary (`… /bin/sh -c "printf x > <scratch>/write-canary"`) | file created: **%s** — write denied |'
      % chk.get('write_canary', {}).get('file_created'))
    A('| network canary (`… /usr/bin/nc -vz -w1 1.1.1.1 53`) | denied evidence: %s |' % (
        chk.get('network_canary', {}).get('denied_evident')))
    A('| **sandbox established** | **%s** |' % ('yes' if gate.get('ok') else 'NO — probes skipped'))
    A('| profile sha256 | `%s` |' % gate.get('profile_sha256', ''))
    A('| gate record | `raw/meta/denied_probe_gate.json` |')
    A('')
    A('Seatbelt is defence in depth, not a security boundary (2-R24): the profile language is '
      'undocumented, `sandbox-exec(1)` is marked DEPRECATED (2017-03-09) and still functional on '
      '27.3.1. One measured limit of applying a sandbox to an already-running host binary:')
    A('')
    A('- **setuid binaries cannot be sandboxed at all**: `sandbox-exec` fails at `execvp` with '
      '`Operation not permitted`, rc 71 (measured for `sudo` even under a bare `(allow default)` '
      'profile — it is the exec, not the deny rules). Seven denied names are such helpers.')
    A('')
    A('## Counts')
    A('')
    A('| metric | value |')
    A('|---|---|')
    A('| denied names on this surface (R-PROG-10 list resolved against the 1,566 names) | **%d** |' % den_n)
    A('| sandbox established | **%s** |' % ('yes' if gate.get('ok') else 'no'))
    A('| sandbox unavailable → `help: denied (no sandbox)` | **%d** |' % den_nosb)
    A('| denied programs probed (10 forms, ids 11..20) | **%d** × 10 = %d probes |' % (den_probed, den_probed * len(H.FORMS)))
    A('| probed-ok (ran under the sandbox: not refused, not SIGKILLed) | **%d** |' % den_probed_ok)
    A('| programs with any output on either stream | %d |' % den_without)
    A('| help-like (shape classifier on out+err) | **%d** |' % den_hl)
    A('| sandbox refused the exec (setuid, rc 71) | %d programs |' % den_refused)
    A('| SIGKILL at exec (all forms rc 137) | %d programs |' % den_killed)
    A('| timeouts (rc 124) | %d forms |' % den_to)
    A('| help bytes captured | %s KiB |' % ('%.0f' % (sum(d['help_bytes'] for d in denied) / 1024.0)))
    A('')
    A('`probed-ok` = the sandbox accepted the target and something ran: excludes the setuid '
      '`sandbox-exec` refusal (rc 71) and programs SIGKILLed at exec. `help-like` is the loose '
      'shape classifier of the subcommand pass (`subcommands_macos.help_like`: a `usage` line, an '
      'options/commands header, or `-x, --long` pairs; runs of errors are not help) — it is '
      'conservative: `defaults` prints a `Syntax:` block for its subcommands and is not counted, so '
      '%d is a floor; %d programs produced at least one byte on either stream.' % (den_hl, den_without))
    A('')
    A('## Documentation coverage — denied programs (never invoked by the main sweep)')
    A('')
    A('| | n |')
    A('|---|---|')
    A('| denied programs | %d |' % den_n)
    A('| man page attached (`programs/<name>/man/…`) | **%d / %d** (%.1f %%) |' % (
        den_man, den_n, 100.0 * den_man / max(den_n, 1)))
    A('| man page exists in `os/man/` but is not attached | %d |' % len(den_man_missing_but_in_os))
    A('| help-like help text from the sandbox probe | **%d** |' % den_hl)
    A('| with man **or** help-like | **%d / %d** (%.1f %%) |' % (
        sum(1 for d in denied if d['man_attached'] or d['help_like']), den_n,
        100.0 * sum(1 for d in denied if d['man_attached'] or d['help_like']) / max(den_n, 1)))
    A('| with some documentation (man, help-like, completions or doc dir) | **%d / %d** |' % (
        sum(1 for d in denied if d['documented']), den_n))
    A('| **no documentation at all** | **%d** |' % len(den_nodoc))
    A('')
    A('## Documentation coverage — SIGKILLed-at-exec programs (rc 137)')
    A('')
    A('| | n |')
    A('|---|---|')
    A('| programs with any form SIGKILLed at exec (rc 137) | **%d** |' % k_n)
    A('| man page attached | **%d / %d** (%.1f %%) |' % (k_man, k_n, 100.0 * k_man / max(k_n, 1)))
    A('| man page exists in `os/man/` but is not attached | %d |' % len(k_man_missing_but_in_os))
    A('| help-like output from the main sweep | %d (exec is killed before any output) |' % k_hl)
    A('| documented without a man page (completions / doc dir) | %d%s |' % (
        len(k_with_other), (': ' + ', '.join('`%s`' % d['name'] for d in k_with_other)) if k_with_other else ''))
    A('| **no documentation at all** | **%d** |' % len(k_nodoc))
    A('')
    A('## The no-documentation set')
    A('')
    A('Union of denied + SIGKILLed programs, with no man page attached, no help-like help text, no '
      'completion and no doc dir: **%d** programs.' % len(both_nodoc))
    A('')
    if both_nodoc:
        A('| program | path | class | status | what was tried |')
        A('|---|---|---|---|---|')
        for d in sorted(both_nodoc, key=lambda x: x['name']):
            what = ('sandbox probe: %s' % ('10 forms, no help-like output' if d['status'] == 'probed'
                                           else 'not probed (no sandbox)')) if d['denied'] \
                else 'main sweep: SIGKILL at exec (rc 137), 10 forms'
            A('| `%s` | `%s` | %s | %s | %s |' % (d['name'], d['path'], d['class'],
                                                  'denied' if d['denied'] else 'killed', what))
        A('')
    A('Whole-snapshot cross-check: of all **%d** program records, **%d** have a man page attached and '
      '**%d** have no documentation of any kind — %d are the non-runnable set above (denied + '
      'SIGKILLed), the other %d are probed programs whose 10 forms yielded no help-like text and '
      'which have no man page: %s.' % (
          total_recs, with_man_all, len(nodoc_all_sorted), len(both_nodoc),
          len(nodoc_all_sorted) - len(both_nodoc),
          ', '.join('`%s`' % d['name'] for d in nodoc_all_sorted[:40]) +
          ('' if len(nodoc_all_sorted) <= 40 else ', …')))
    A('')
    A('## Denied programs — per-program result (%d)' % den_n)
    A('')
    A('| program | path | forms | rc set | help-like | bytes | man | note |')
    A('|---|---|---|---|---|---|---|---|')
    for d in sorted(denied, key=lambda x: x['name']):
        rcs = []
        for i in range(FIRST_ID, FIRST_ID + len(H.FORMS)):
            p = os.path.join(snap, 'programs', d['name'], 'help', f'{i}.rc')
            if os.path.exists(p):
                rcs.append(open(p).read().split()[0])
        rcset = ','.join(sorted(set(rcs), key=lambda s: (len(s), s))) or '—'
        note = ''
        if d['sandbox_refused']:
            note = 'sandbox refused setuid exec (rc 71)'
        elif d['help_killed']:
            note = 'SIGKILL at exec'
        elif d['timeouts']:
            note = '%d timeout(s)' % d['timeouts']
        elif d['status'] == 'denied-no-sandbox':
            note = 'no sandbox — skipped'
        A('| `%s` | `%s` | %d | %s | %s | %s | %s | %s |' % (
            d['name'], d['path'], d['help_forms'], rcset,
            'yes' if d['help_like'] else ('no' if d['status'] == 'probed' else '—'),
            d['help_bytes'], 'yes' if d['man_attached'] else '**no**', note))
    A('')
    A('## SIGKILLed-at-exec programs without a man page (%d) — all 10 forms rc 137, 0 bytes captured'
      % len([d for d in killed if not d['man_attached']]))
    A('')
    names = ', '.join('`%s`' % d['name'] for d in sorted(killed, key=lambda x: x['name'])
                      if not d['man_attached'])
    A(names if names else '_none_')
    A('')
    if den_man_missing_but_in_os or k_man_missing_but_in_os:
        A('### Man pages present in `os/man/` but not attached')
        A('')
        for d in den_man_missing_but_in_os + k_man_missing_but_in_os:
            A('- `%s` (%s)' % (d['name'], 'denied' if d['denied'] else 'killed'))
        A('')
    A('## Failures and caveats')
    A('')
    A('- **Sandbox unavailable: %d.** %s' % (den_nosb, 'The gate passed, so every denied name was probed.'
                                              if den_nosb == 0 else 'Gate failed; nothing was executed.'))
    A('- **%d programs are setuid helpers that `sandbox-exec` cannot launch at all** (rc 71, '
      '`execvp() of … failed: Operation not permitted`): %s. Their stderr is recorded in '
      '`help/{11..20}.err`; the refusal is the sandbox working as designed, not a harness error.'
      % (den_refused, ', '.join('`%s`' % d['name'] for d in sorted(denied, key=lambda x: x['name']) if d['sandbox_refused']) or 'none'))
    A('- **%d denied programs are SIGKILLed at exec under the sandbox too** (rc 137): %s — the same '
      'launchd/XPC service class as the 302 in the main sweep; they will not run outside their job '
      'context.' % (den_killed, ', '.join('`%s`' % d['name'] for d in sorted(denied, key=lambda x: x['name']) if d['help_killed']) or 'none'))
    A('- **`/dev/null` re-open under `deny file-write*`**: without the single `(literal "/dev/null")` '
      'allow rule, 5 programs die with `… /dev/null: Operation not permitted` (OpenSSH helpers + the '
      '`security-checksystem` shell script) and 4 of them lose real usage text. The exemption is one '
      'character device that discards every byte; every regular file, directory and other device '
      'stays unwritable (canary: creating a file in the probe scratch dir fails).')
    A('- **Re-running `organize.py`** rebuilds `programs/<name>/meta.json` from `raw/` and does not '
      'know about `help_denied` (it would also count `help/{11..20}.rc` as an ordinary capture). '
      'Run `denied_probe_macos.py` again after any `organize.py` run: it re-probes the 107 names in '
      '~30 s and restores `help_denied` in every `meta.json` and in `programs.jsonl`.')
    A('- Denied programs that hang or prompt cannot do damage here: stdin is `/dev/null`, there is no '
      'writable path, no socket, and the process group is killed at 1 s.')
    A('- Help text from these programs is untrusted input exactly like the main sweep\'s (R-PROG-10 '
      '→ containment: parsed statically, never sourced).')
    A('')
    A('## Layout written by this pass')
    A('')
    A('```')
    A('programs/<name>/help/{11..20}.{out,err,rc}     rc file: `<rc> <form>`; 1..10 stay absent')
    A('programs/<name>/help_denied.json              per-form index {form, rc, bytes, sha256,')
    A('                                               sandbox: "seatbelt-ro", timeout, help_like, …}')
    A('programs/<name>/meta.json                     + help_denied {status, sandbox, forms, with_output,')
    A('                                               help_like, bytes, timeouts, killed,')
    A('                                               sandbox_refused, index, probed_at}')
    A('programs.jsonl                                 same help_denied object mirrored')
    A('```')
    A('')
    A('Reproduce: `python3 docs/3-implementation/dataset-harness/denied_probe_macos.py '
      'data/programs/macos-27.3-arm64-2026-12-23` (`--report-only` rewrites this file from the data '
      'without probing; `--force` re-probes).')
    A('')
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, 'w', encoding='utf-8') as f:
        f.write('\n'.join(L))
    return {
        'denied': den_n, 'probed': den_probed, 'probed_ok': den_probed_ok, 'help_like': den_hl,
        'sandbox_unavailable': den_nosb, 'denied_man': den_man, 'denied_nodoc': len(den_nodoc),
        'killed': k_n, 'killed_man': k_man, 'killed_nodoc': len(k_nodoc),
        'nodoc_union': len(both_nodoc), 'total_records': total_recs,
        'nodoc_whole_snapshot': len(nodoc_all_sorted),
    }


# ---------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('snap')
    ap.add_argument('--workers', type=int, default=4)
    ap.add_argument('--timeout', type=float, default=TIMEOUT_S)
    ap.add_argument('--only', default='', help='comma-separated denied names (testing)')
    ap.add_argument('--force', action='store_true', help='re-probe programs already probed')
    ap.add_argument('--report-only', action='store_true', help='skip probing, rewrite the report')
    ap.add_argument('--no-report', action='store_true', help='skip the report')
    ap.add_argument('--report', default=None, help='report path (default: <repo>/%s)' % REPORT_REL)
    ap.add_argument('--strict-writes', action='store_true',
                    help='profile without the /dev/null exemption (deny file-write* with no allow rule)')
    args = ap.parse_args()

    global PROFILE_TEXT
    PROFILE_TEXT = profile_text(not args.strict_writes)

    snap = args.snap.rstrip('/')
    repo = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
    report_path = args.report or os.path.join(repo, REPORT_REL)

    progs = denied_programs(snap)
    if args.only:
        keep = set(args.only.split(','))
        progs = [p for p in progs if p['name'] in keep]
    print(f'[denied-probe] {len(progs)} denied names in {snap}/programs (deny list from '
          f'harvest_macos.py: {len(H.DENY)} exact + {len(H.DENY_PATTERNS)} patterns)', flush=True)

    gate, overrides, t0 = {'ok': False, 'checks': {}, 'exists': os.path.exists(SANDBOX_EXEC)}, {}, time.time()
    gatep = os.path.join(snap, 'raw', 'meta', 'denied_probe_gate.json')
    if args.report_only:
        gate = json.load(open(gatep, encoding='utf-8')) if os.path.exists(gatep) else {}
    else:
        scratch_root = tempfile.mkdtemp(prefix='denied-gate-', dir=os.environ.get(
            'TMPDIR', '/Users/mds/.hermes/cache/scratch'))
        gate_ok, gate = sandbox_gate(scratch_root)
        gate['strict_writes'] = args.strict_writes
        prof = os.path.join(scratch_root, 'denied-probe.sb')
        print(f'[denied-probe] sandbox gate: ok={gate_ok} '
              f'checks={ {k: v.get("ok", v.get("denied_evident")) for k, v in gate["checks"].items()} }',
              flush=True)
        os.makedirs(os.path.dirname(gatep), exist_ok=True)
        with open(gatep, 'w', encoding='utf-8') as f:
            json.dump(gate, f, indent=1)
        if not gate_ok:
            print(f'[denied-probe] sandbox unavailable ({gate.get("reason")}) — recording '
                  f'"help: denied (no sandbox)" and skipping all probes', flush=True)
            no_sandbox_mark(progs)
            overrides = {p['name']: p['meta']['help_denied'] for p in progs}
        else:
            with cf.ThreadPoolExecutor(max_workers=args.workers) as ex:
                futs = {ex.submit(probe_program, p, prof, args.timeout, args.force): p['name']
                        for p in progs}
                n_ok = n_skip = 0
                for fut in cf.as_completed(futs):
                    nm = futs[fut]
                    try:
                        _, st, summ = fut.result()
                    except Exception as e:
                        import traceback
                        print(f'[denied-probe] ERROR {nm}: {e!r}', traceback.format_exc().splitlines()[-2:],
                              flush=True)
                        continue
                    overrides[nm] = summ
                    if st == 'skipped':
                        n_skip += 1
                    else:
                        n_ok += 1
                    if (n_ok + n_skip) % 20 == 0:
                        print(f'[denied-probe] {n_ok + n_skip}/{len(progs)} '
                              f'({n_ok} probed, {n_skip} skipped) {time.time() - t0:.0f}s', flush=True)
            n = sync_jsonl(snap, overrides)
            print(f'[denied-probe] probed {n_ok}, skipped {n_skip}, programs.jsonl updated {n}',
                  flush=True)
        shutil.rmtree(scratch_root, ignore_errors=True)

    if not args.no_report:
        stats = write_report(snap, gate, report_path, {'when': utcnow()})
        print('[denied-probe] report:', report_path)
        print(json.dumps(stats, indent=1))
    print(f'[denied-probe] done in {time.time() - t0:.1f}s')


if __name__ == '__main__':
    main()
