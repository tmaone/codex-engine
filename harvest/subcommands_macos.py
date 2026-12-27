#!/usr/bin/env python3
"""Subcommand help pass — macOS host, spec 22 §4 step 4 (depth 2).

usage: subcommands_macos.py <snapshot-dir> <stage> [options]

stages
  candidates   parse the captured program-level help (programs/<name>/help/*.out,*.err) with the
               tolerant parser (subcmd_parse.py) and write
               <snap>/subcommands_candidates.jsonl {program, candidates:[...], evidence:[...]}
  probe        probe `<prog> <sub> --help`, `<prog> <sub> -h`, `<prog> help <sub>` for every
               candidate (resumable: per-program .done), then depth 2 (sub-subcommands) only
               where the sub help output shows a command list with >= 2 candidates.
               Same contract as harvest_macos.py (R-PROG-10): absolute path, no shell, env
               allow-list, stdin /dev/null, scratch cwd, 1 s timeout + process-group kill,
               256 KiB per-stream cap, deny list never invoked (also at subcommand position),
               seatbelt write/network deny.
  jsonl        collect every probed argv into <snap>/subcommands.jsonl and summarize.

Layout: programs/<name>/sub/<sub>/[<subsub>/]{meta.json,<i>.out,<i>.err,<i>.rc,<i>.txt}
        <i>.txt = stdout + stderr concatenation (the `text_file` of the JSONL record).
        <i> in 1..3 maps to SUB_FORMS = ['--help', '-h', 'help'] (recorded in meta.json).
"""
import argparse, datetime, fnmatch, hashlib, json, os, re, resource, shutil, signal, subprocess
import sys, tempfile, time
import concurrent.futures as cf

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from subcmd_parse import extract_candidates                         # noqa: E402

FORMS = ['--help', '-h', '-help', '-?', '--usage', '-H', 'help', 'h', '?', 'usage']
SUB_FORMS = ['--help', '-h', 'help']          # index 1..3; 'help' -> argv [prog, 'help', sub]

OUT_CAP = 256 * 1024
TIMEOUT_S = 1.0
WORKERS = 6

# 2-R76: a probe that timed out or died from a signal is a capture FAILURE, not help text
# (coreutils timeout prints "timeout: the monitored command dumped core"; the shell adds
# "Segmentation fault" / "Aborted" / "Killed").  Stored empty + <i>.failed marker instead.
CAPTURE_FAILURE_RE = re.compile(
    rb'(?im)^\s*(?:timeout: the monitored command dumped core|Segmentation fault|Aborted|Killed'
    rb'|Illegal instruction|Floating point exception)\b|\bdumped core\b')


def capture_failed(rc, out_b, err_b):
    """True when a help probe failed (timeout / signal death) or left only a harness message.

    Only rc 124 (the probe's own timeout) and the failure TEXT are criteria: a program may
    legitimately print usage to stderr and exit 255 (iproute2), so rc >= 125 is not a failure."""
    if rc == 124:
        return True
    for b in (out_b or b'', err_b or b''):
        if b and len(b.splitlines()) <= 3 and CAPTURE_FAILURE_RE.search(b):
            return True
    return False
LOCALE = 'en_US.UTF-8'
ENV_KEYS = ['PATH', 'LC_ALL', 'LANG', 'TMPDIR', 'MANPAGER']
MANPAGER = 'cat'

# ---- same deny list as harvest_macos.py (R-PROG-10) --------------------------------------------
DENY_EXACT = set("""
rm dd mkfs shutdown reboot kill killall su sudo launchctl diskutil hdiutil nvram pmset
softwareupdate tmutil fdesetup security csrutil spctl sysadminctl mount umount chmod chown
chpasswd passwd dscl dscacheutil kvno login logout
mv rmdir truncate unlink halt systemsetup
asr bless fdisk fsck ifconfig install ipconfig kextload kmutil ndp networksetup pfctl pkill
purge route scutil sysctl zic chflags chgrp defaults arp at batch crontab
""".split())
DENY_PATTERNS = ['newfs*', 'mkfs*', 'fsck*', 'reset-ssh-*', '*obliterat*', '*sysdiagnose*',
                 'diskimages*', 'corestoragehelper*']
LIBEXEC_EXTRA = set("""
rootless-init security-checksystem mount_url smb-migrate-preferences smb-sync-preferences tftpd
sshd-keygen-wrapper sshd-session sshd-auth ssh-keysign ssh-pkcs11-helper ssh-sk-helper
pboard getty java_home mdmclient installer-core pcapd watchdogd DumpPanic spindump_agent
ReportMemoryException security_authtrampoline
""".split())
DENY = DENY_EXACT | LIBEXEC_EXTRA


def is_denied(name):
    if name in DENY:
        return True
    return any(fnmatch.fnmatchcase(name, pat) for pat in DENY_PATTERNS)


def utcnow():
    return datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


# ---- probe plumbing ----------------------------------------------------------------------------

class Prober:
    def __init__(self, snap, timeout, workers, sandbox):
        self.snap = snap
        self.timeout = timeout
        self.workers = workers
        self.scratch_root = tempfile.mkdtemp(prefix='machsub-',
                                             dir=os.environ.get('TMPDIR',
                                                                '/Users/mds/.hermes/cache/scratch'))
        self.use_sandbox = sandbox and os.path.exists('/usr/bin/sandbox-exec')
        self.profile_fmt = ('(version 1)(allow default)(deny file-write*)(deny network*)'
                            '(allow file-write* (subpath "{root}"))') if self.use_sandbox else None
        self.probe_env = {'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': LOCALE,
                          'LANG': LOCALE, 'MANPAGER': MANPAGER}

    def close(self):
        shutil.rmtree(self.scratch_root, ignore_errors=True)

    def one_probe(self, argv, sdir, profile):
        out_p = os.path.join(sdir, 'stdout')
        err_p = os.path.join(sdir, 'stderr')
        env = dict(self.probe_env)
        env['TMPDIR'] = sdir

        def pre():
            os.setsid()
            resource.setrlimit(resource.RLIMIT_FSIZE, (OUT_CAP, OUT_CAP))
            resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

        full = (['/usr/bin/sandbox-exec', '-p', profile] if profile else []) + argv
        timed_out = False
        with open(out_p, 'wb') as fo, open(err_p, 'wb') as fe:
            try:
                pr = subprocess.Popen(full, cwd=sdir, env=env, stdin=subprocess.DEVNULL,
                                      stdout=fo, stderr=fe, preexec_fn=pre, close_fds=True)
            except OSError as e:
                fo.write(f'harvest: exec failed: {e}\n'.encode())
                return 126, False
            try:
                pr.wait(timeout=self.timeout)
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
        rc = 124 if timed_out else pr.returncode
        if rc is not None and rc < 0:
            rc = 128 - rc
        return rc, timed_out


def safe_dirname(name):
    s = re.sub(r'[^A-Za-z0-9._:@+-]', '_', name)
    s = s.strip('.')
    if not s or s in ('..', '.'):
        s = '_x'
    if len(s) > 80:
        s = s[:60] + '-' + hashlib.sha1(name.encode()).hexdigest()[:8]
    return s


def probe_argv_set(prober, progname, prog_path, subs, outdir, depth, exclude=None):
    """Probe the 3 sub help forms for each argv-tail in `subs` into outdir/<safe>/...

    `exclude` (depth 2): names already probed at depth 1 for this program — sub help often
    repeats the top-level command list (openssl), which must not be re-probed as sub-subcommands.
    """
    exclude = exclude or set()
    os.makedirs(outdir, exist_ok=True)
    results = []
    sdir = tempfile.mkdtemp(prefix='p-', dir=prober.scratch_root)
    profile = prober.profile_fmt.format(root=sdir) if prober.profile_fmt else None
    try:
        for sub in subs:
            name = sub[-1]
            d = os.path.join(outdir, safe_dirname(name))
            os.makedirs(d, exist_ok=True)
            forms_meta = []
            texts = []
            for i, form in enumerate(SUB_FORMS, 1):
                wd = os.path.join(sdir, 'w')
                os.makedirs(wd, exist_ok=True)
                if form == 'help':
                    argv = [prog_path, 'help'] + sub
                else:
                    argv = [prog_path] + sub + [form]
                rc, to = prober.one_probe(argv, wd, profile)
                out_b = b''
                err_b = b''
                for stream, suffix in (('stdout', '.out'), ('stderr', '.err')):
                    src = os.path.join(wd, stream)
                    b = b''
                    if os.path.exists(src):
                        with open(src, 'rb') as fi:
                            b = fi.read(OUT_CAP)
                    if suffix == '.out':
                        out_b = b
                    else:
                        err_b = b
                    with open(os.path.join(d, f'{i}{suffix}'), 'wb') as fo:
                        fo.write(b)
                txt = out_b
                if err_b:
                    txt = out_b + (b'\n' if out_b and not out_b.endswith(b'\n') else b'') + err_b
                # 2-R76: a failed capture (timeout / signal death / harness message) is stored as
                # an empty capture with an <i>.failed marker — never as help text.
                if capture_failed(rc, out_b, err_b):
                    out_b = err_b = txt = b''
                    for suffix in ('.out', '.err', '.txt'):
                        with open(os.path.join(d, f'{i}{suffix}'), 'wb') as fo:
                            fo.write(b'')
                    with open(os.path.join(d, f'{i}.failed'), 'w') as fo:
                        fo.write(f'capture-failed rc={rc} (signal/timeout or failure text; 2-R76)\n')
                else:
                    with open(os.path.join(d, f'{i}.txt'), 'wb') as fo:
                        fo.write(txt)
                with open(os.path.join(d, f'{i}.rc'), 'w') as fo:
                    fo.write(f'{rc} {form}\n')
                forms_meta.append({
                    'i': i, 'form': form, 'argv': argv, 'rc': rc, 'timed_out': to,
                    'out': f'{i}.out', 'err': f'{i}.err', 'rc_file': f'{i}.rc',
                    'txt': f'{i}.txt', 'bytes': len(txt), 'sha256': sha256_bytes(txt),
                })
                texts.append(txt)
                shutil.rmtree(wd, ignore_errors=True)
            # depth-2 candidate extraction: a command list must be visible with >= 2 candidates
            d2, d2_ev = [], []
            if depth < 2:
                seen = set()
                for txt in texts:
                    c, ev = extract_candidates(txt, progname)
                    for nm in c:
                        if is_denied(nm) or nm in exclude:
                            continue
                        if nm not in seen:
                            seen.add(nm)
                            d2.append(nm)
                            for e in ev:
                                if e['name'] == nm:
                                    d2_ev.append(e)
                                    break
                block_ev = [e for e in d2_ev if e['strategy'] != 'usage']
                if len(d2) < 2 or len(block_ev) < 2:
                    d2, d2_ev = [], []
            meta = {'program': progname, 'path': list(sub), 'depth': depth,
                    'prog_path': prog_path, 'forms': forms_meta,
                    'subcandidates': d2, 'subcandidate_evidence': d2_ev,
                    'probed_at': utcnow()}
            with open(os.path.join(d, 'meta.json'), 'w') as fo:
                json.dump(meta, fo, indent=1)
            results.append(meta)
    finally:
        shutil.rmtree(sdir, ignore_errors=True)
    return results


# ---- stages ------------------------------------------------------------------------------------

def read_help_texts(snap, name):
    hd = os.path.join(snap, 'programs', name, 'help')
    texts, seen = [], set()
    for i in range(1, len(FORMS) + 1):
        for suf in ('.out', '.err'):
            p = os.path.join(hd, f'{i}{suf}')
            if os.path.exists(p):
                try:
                    with open(p, 'rb') as f:
                        b = f.read()
                except OSError:
                    continue
                if b.strip():
                    h = sha256_bytes(b)
                    if h in seen:
                        continue
                    seen.add(h)
                    texts.append((f'{i}{suf}', b))
    return texts


def load_programs(snap):
    progs = []
    root = os.path.join(snap, 'programs')
    for name in sorted(os.listdir(root)):
        mp = os.path.join(root, name, 'meta.json')
        if not os.path.exists(mp):
            continue
        try:
            m = json.load(open(mp))
        except Exception:
            continue
        progs.append(m)
    return progs


def stage_candidates(snap, limit=0):
    progs = load_programs(snap)
    if limit:
        progs = progs[:limit]
    out = os.path.join(snap, 'subcommands_candidates.jsonl')
    n_cand = n_prog_with = 0
    rows = []
    for m in progs:
        name = m['name']
        texts = read_help_texts(snap, name)
        seen, cands, ev = set(), [], []
        for src, b in texts:
            c, e = extract_candidates(b, name)
            for nm in c:
                if nm not in seen:
                    seen.add(nm)
                    cands.append(nm)
                    x = next((z for z in e if z['name'] == nm), {'name': nm})
                    x = dict(x)
                    x['source'] = src
                    ev.append(x)
        if cands:
            n_prog_with += 1
            n_cand += len(cands)
        rows.append({'program': name, 'path': m.get('path') or (m.get('paths') or [''])[0],
                     'denied': bool(m.get('denied')) or is_denied(name),
                     'class': m.get('class'),
                     'candidates': cands, 'evidence': ev})
    with open(out, 'w') as f:
        for r in rows:
            f.write(json.dumps(r) + '\n')
    print(f'candidates: {len(rows)} programs, {n_prog_with} with candidates, {n_cand} candidates '
          f'-> {out}')
    top = sorted(rows, key=lambda r: -len(r['candidates']))[:25]
    for r in top:
        print(f"  {len(r['candidates']):5d}  {r['program']}")
    return rows


def stage_probe(snap, args):
    progs = load_programs(snap)
    if args.only:
        keep = set(args.only.split(','))
        progs = [p for p in progs if p['name'] in keep]
    cand_rows = {}
    for line in open(os.path.join(snap, 'subcommands_candidates.jsonl')):
        r = json.loads(line)
        cand_rows[r['program']] = r
    prober = Prober(snap, args.timeout, args.workers, not args.no_sandbox)
    log = open(os.path.join(snap, 'subcommands_probe.log'), 'a')

    def logline(*a):
        s = ' '.join(str(x) for x in a)
        line = f'[{utcnow()}] {s}'
        print(line, flush=True)
        log.write(line + '\n')
        log.flush()

    logline(f'== subcommand probe start resume={args.resume} workers={args.workers} '
            f'sandbox={not args.no_sandbox} timeout={args.timeout}')

    todo = []
    skipped_cands = {}
    for m in progs:
        name = m['name']
        if is_denied(name) or m.get('denied'):
            continue
        r = cand_rows.get(name)
        if not r:
            continue
        cands = [c for c in r['candidates'] if not is_denied(c)]
        dropped = [c for c in r['candidates'] if is_denied(c)]
        if dropped:
            skipped_cands[name] = dropped
        if not cands:
            continue
        subroot = os.path.join(snap, 'programs', name, 'sub')
        done = os.path.join(subroot, '.done')
        if args.resume and os.path.exists(done):
            continue
        todo.append((name, m, cands, subroot))


    logline(f'{len(todo)} programs to probe, {sum(len(t[2]) for t in todo)} depth-1 candidates; '
            f'deny-listed candidates skipped: {skipped_cands or "none"}')
    if skipped_cands:
        json.dump(skipped_cands, open(os.path.join(snap, 'subcommands_denied_candidates.json'),
                                      'w'), indent=1)

    def work(item):
        name, m, cands, subroot = item
        ppath = m.get('path') or (m.get('paths') or [''])[0]
        t0 = time.time()
        if os.path.isdir(subroot) and not args.resume:
            shutil.rmtree(subroot)
        os.makedirs(subroot, exist_ok=True)
        # depth 1
        res1 = probe_argv_set(prober, name, ppath, [[c] for c in cands], subroot, 1,
                              exclude=set(cands))
        # depth 2
        n2_progs = 0
        n2_cands = 0
        for meta in res1:
            subs = meta.get('subcandidates') or []
            if not subs:
                continue
            subdir = os.path.join(subroot, safe_dirname(meta['path'][-1]))
            if args.max_depth2 and len(subs) > args.max_depth2:
                meta['subcandidates_truncated_to'] = args.max_depth2
                with open(os.path.join(subdir, 'meta.json'), 'w') as fo:
                    json.dump(meta, fo, indent=1)
                subs = subs[:args.max_depth2]
            n2_progs += 1
            n2_cands += len(subs)
            probe_argv_set(prober, name, ppath,
                           [[meta['path'][-1], s] for s in subs], subdir, 2,
                           exclude=set(cands) | {meta['path'][-1]})
        with open(os.path.join(subroot, '.done'), 'w') as f:
            f.write(utcnow() + '\n')
        return name, len(cands), n2_progs, n2_cands, time.time() - t0

    t0 = time.time()
    n = tot1 = tot2 = 0
    with cf.ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = {ex.submit(work, it): it[0] for it in todo}
        for fut in cf.as_completed(futs):
            nm = futs[fut]
            try:
                _, c1, p2, c2, secs = fut.result()
                tot1 += c1
                tot2 += c2
                n += 1
                if n % 5 == 0 or c1 >= 10 or c2:
                    logline(f'{nm}: {c1} subs, {p2} depth-2 parents, {c2} depth-2 cands, '
                            f'{secs:.1f}s  [{n}/{len(todo)}]')
            except Exception as e:
                import traceback
                logline('ERROR', nm, repr(e), traceback.format_exc().strip().splitlines()[-2:])
    logline(f'== subcommand probe done: {n}/{len(todo)} programs, depth1={tot1} '
            f'depth2={tot2}, {time.time() - t0:.0f}s')
    prober.close()
    log.close()


HELP_LIKE_RE = re.compile(r'(?i)(\busage\b|\boptions?:|\bcommands?:|^\s*-\w,?\s+--|--help\b)|\busage\b')


def help_like(t):
    """Loose shape classifier: does this probe text look like help rather than an error?"""
    if not t.strip():
        return False
    low = t.lower()
    if 'unrecognized command' in low or 'unknown command' in low or \
            'is an invalid command' in low:
        return False
    if re.search(r'(?i)\busage\b', t):
        return True
    if re.search(r'(?im)^\s*(options|commands|subcommands|flags)\s*:?\s*$', t):
        return True
    if re.search(r'(?i)(^|\s)-[a-zA-Z],?\s+--[a-zA-Z]', t):
        return True
    return False


def stage_jsonl(snap, args):
    root = os.path.join(snap, 'programs')
    out = os.path.join(snap, 'subcommands.jsonl')
    n_lines = 0
    per_prog = {}
    per_depth = {1: 0, 2: 0}
    hits = {}
    help_hits = {}
    misses = {}
    failures = {'timeout': 0, 'all_empty': 0, 'nz_rc_with_text': 0}
    with open(out, 'w') as f:
        for name in sorted(os.listdir(root)):
            subroot = os.path.join(root, name, 'sub')
            if not os.path.isdir(subroot):
                continue
            cnt = 0
            per_sub_hl = {}
            for dirpath, dirnames, filenames in os.walk(subroot):
                dirnames.sort()
                mp = os.path.join(dirpath, 'meta.json')
                if not os.path.exists(mp):
                    continue
                meta = json.load(open(mp))
                key = tuple(meta['path'])
                for fm in meta['forms']:
                    txtp = os.path.join(dirpath, fm['txt'])
                    try:
                        with open(txtp, 'rb') as fi:
                            b = fi.read()
                    except OSError:
                        b = b''
                    hl = help_like(b.decode('utf-8', 'replace'))
                    if hl:
                        per_sub_hl[key] = True
                    rec = {
                        'program': meta['program'], 'path': meta['path'],
                        'depth': meta['depth'], 'form': fm['form'], 'form_id': str(fm['i']),
                        'argv': fm['argv'],
                        'rc': fm['rc'], 'timed_out': fm['timed_out'],
                        'bytes': len(b), 'sha256': sha256_bytes(b),
                        'help_like': hl,
                        'text_file': os.path.relpath(txtp, snap),
                        'stream': 'combined',
                        'truncated': len(b) >= OUT_CAP,
                        'out_file': os.path.relpath(os.path.join(dirpath, fm['out']), snap),
                        'err_file': os.path.relpath(os.path.join(dirpath, fm['err']), snap),
                    }
                    f.write(json.dumps(rec) + '\n')
                    n_lines += 1
                    cnt += 1
                    per_depth[meta['depth']] += 1
                    if rec['timed_out']:
                        failures['timeout'] += 1
            per_prog[name] = per_prog.get(name, 0) + cnt
            d1 = [d for d in sorted(os.listdir(subroot))
                  if os.path.isdir(os.path.join(subroot, d))]
            nh = 0
            for d in d1:
                p = os.path.join(subroot, d)
                if any(os.path.getsize(os.path.join(p, f)) > 0
                       for f in ('1.txt', '2.txt', '3.txt')
                       if os.path.exists(os.path.join(p, f))):
                    nh += 1
            hits[name] = nh
            help_hits[name] = sum(1 for k, v in per_sub_hl.items()
                                  if v and len(k) == 1)
            if d1 and nh == 0:
                misses[name] = len(d1)
    n_sub = sum(len([d for d in os.listdir(os.path.join(root, n, 'sub'))
                     if os.path.isdir(os.path.join(root, n, 'sub', d))])
                for n in per_prog)
    # depth-2 counts
    n_d2 = 0
    for n in per_prog:
        for d in os.listdir(os.path.join(root, n, 'sub')):
            p = os.path.join(root, n, 'sub', d)
            if os.path.isdir(p):
                n_d2 += len([x for x in os.listdir(p)
                             if os.path.isdir(os.path.join(p, x))])
    summary = {
        'generated': utcnow(), 'jsonl': os.path.basename(out), 'probe_lines': n_lines,
        'lines_by_depth': per_depth,
        'programs_with_subprobes': len(per_prog),
        'programs_with_hits': sum(1 for v in hits.values() if v > 0),
        'programs_with_help_like': sum(1 for v in help_hits.values() if v > 0),
        'subcommands_probed': n_sub,
        'subcommands_with_text': sum(hits.values()),
        'subcommands_without_text': n_sub - sum(hits.values()),
        'subcommands_with_help_like': sum(help_hits.values()),
        'depth2_subcommands_probed': n_d2,
        'failures': failures,
    }
    with open(os.path.join(snap, 'subcommands_summary.json'), 'w') as fo:
        json.dump(summary, fo, indent=1)
    print(json.dumps(summary, indent=1))
    top = sorted(hits.items(), key=lambda kv: -kv[1])[:30]
    print('top programs by subcommands with text:')
    for n, c in top:
        print(f'  {c:5d}  {n}  (probed {len([d for d in os.listdir(os.path.join(root, n, "sub")) if os.path.isdir(os.path.join(root, n, "sub", d))])})')
    return summary


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('snap')
    ap.add_argument('stage', choices=['candidates', 'probe', 'jsonl'])
    ap.add_argument('--resume', action='store_true')
    ap.add_argument('--workers', type=int, default=WORKERS)
    ap.add_argument('--no-sandbox', action='store_true')
    ap.add_argument('--timeout', type=float, default=TIMEOUT_S)
    ap.add_argument('--limit', type=int, default=0)
    ap.add_argument('--only', default='')
    ap.add_argument('--max-depth2', type=int, default=0)
    args = ap.parse_args()
    snap = args.snap.rstrip('/')
    if args.stage == 'candidates':
        stage_candidates(snap, args.limit)
    elif args.stage == 'probe':
        stage_probe(snap, args)
    else:
        stage_jsonl(snap, args)


if __name__ == '__main__':
    main()
