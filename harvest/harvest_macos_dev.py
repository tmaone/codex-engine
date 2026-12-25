#!/usr/bin/env python3
"""Development-landscape harvest — macOS host (native), 2-R48.

usage: harvest_macos_dev.py <snapshot-dir> [--workers N] [--no-sandbox] [--skip-help]
                             [--timeout S] [--only a,b]

Frame (macOS development frame) = the Xcode / Command Line Tools toolchain already present on
the host:
  * /Library/Developer/CommandLineTools/usr/bin                      (the CLT tool binaries)
  * /Applications/Xcode.app/.../Toolchains/XcodeDefault.xctoolchain/usr/bin   (clang, ld, ...)
  * /Applications/Xcode.app/Contents/Developer/usr/bin               (xcodebuild, swiftc helpers, ...)
  * the /usr/bin tool shims that dispatch into the developer dir (codesign identifier
    com.apple.dt.xcode_select.*): clang, git, make, ld, swift, xcodebuild, ... — in the baseline
    they were excluded as dev; here they are the entry points of the dev frame.
Documentation (development level):
  * CLT usr/share/man (man1/5/7), Xcode Developer usr/share/man (1/3/5/7/8),
    XcodeDefault toolchain usr/share/man (1/3/5) and the MacOSX SDK usr/share/man
    (man1..9 + mann: this is where Apple's man2 (270) and man3 (11,533) pages live).  The four
    trees are merged into one os/man (first source wins on a name collision) and per-source
    counts are recorded in raw/meta/docs_sources.tsv.
  * Xcode's own share/ trees (doc, bash-completion, zsh) are tarred when present.

Writes <snap>/raw/... in the same layout as in_container.sh / harvest_macos.py so organize.py
(and organize_dev.py) consume it.  Help probe contract = R-PROG-10 (same as harvest_macos.py):
absolute path, no shell, env allow-list, stdin /dev/null, scratch cwd, 1 s timeout with
process-group kill, 256 KiB/stream cap, deny list never invoked, best-effort seatbelt profile.
"""
import argparse, datetime, hashlib, json, os, re, resource, shutil, signal, subprocess, sys, tarfile, tempfile, time
import concurrent.futures as cf
from fnmatch import fnmatchcase

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harvest_macos as B  # noqa: E402  (helpers: sh, codesign_info, is_denied, utcnow)

CLT = '/Library/Developer/CommandLineTools'
XC = '/Applications/Xcode.app/Contents/Developer'
TOOLCHAIN = XC + '/Toolchains/XcodeDefault.xctoolchain'
SDK_MAN = XC + '/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/usr/share/man'

DEV_DIRS = [CLT + '/usr/bin', TOOLCHAIN + '/usr/bin', XC + '/usr/bin']
SHIM_DIR = '/usr/bin'
SHIM_PREFIX = 'com.apple.dt.xcode_select.'
MAN_SOURCES = [
    ('clt', CLT + '/usr/share/man'),
    ('xcode', XC + '/usr/share/man'),
    ('toolchain', TOOLCHAIN + '/usr/share/man'),
    ('sdk', SDK_MAN),
]
FORMS = B.FORMS
OUT_CAP = 256 * 1024
LOCALE = 'en_US.UTF-8'


def census():
    rows, skipped = [], []
    for d in DEV_DIRS:
        if not os.path.isdir(d):
            skipped.append({'dir': d, 'reason': 'dir-missing'})
            continue
        for name in sorted(os.listdir(d)):
            p = os.path.join(d, name)
            try:
                st = os.stat(p)
            except OSError as e:
                skipped.append({'dir': d, 'path': p, 'reason': f'stat:{e.strerror}'})
                continue
            import stat as sm
            if not sm.S_ISREG(st.st_mode) or not (st.st_mode & 0o111):
                continue
            rows.append({'path': p, 'name': name, 'real': os.path.realpath(p),
                         'inode': f'{st.st_dev}:{st.st_ino}', 'size': st.st_size,
                         'mode': oct(st.st_mode), 'source': 'dev-dir'})
    # the /usr/bin shims that dispatch into the developer dir
    for name in sorted(os.listdir(SHIM_DIR)):
        p = os.path.join(SHIM_DIR, name)
        try:
            st = os.stat(p)
        except OSError:
            continue
        import stat as sm
        if not (sm.S_ISREG(st.st_mode) and st.st_mode & 0o111):
            continue
        cs = B.codesign_info(p)
        if not (cs.get('identifier') or '').startswith(SHIM_PREFIX):
            continue
        rows.append({'path': p, 'name': name, 'real': os.path.realpath(p),
                     'inode': f'{st.st_dev}:{st.st_ino}', 'size': st.st_size,
                     'mode': oct(st.st_mode), 'source': 'xcode_select-shim',
                     'identifier': cs.get('identifier')})
    return rows, skipped


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('snap')
    ap.add_argument('--workers', type=int, default=4)
    ap.add_argument('--no-sandbox', action='store_true')
    ap.add_argument('--skip-help', action='store_true')
    ap.add_argument('--resume', action='store_true')
    ap.add_argument('--timeout', type=float, default=1.0)
    ap.add_argument('--only', default='')
    a = ap.parse_args()
    snap = a.snap.rstrip('/')
    raw = os.path.join(snap, 'raw')
    meta = os.path.join(raw, 'meta')
    helpdir = os.path.join(raw, 'help')
    tardir = os.path.join(raw, 'tar')
    for d in (meta, helpdir, tardir):
        os.makedirs(d, exist_ok=True)
    logf = open(os.path.join(raw, 'harvest.log'), 'a')
    def log(*x):
        s = ' '.join(str(i) for i in x)
        print(f'[{B.utcnow()}] {s}', flush=True)
        logf.write(f'[{B.utcnow()}] {s}\n'); logf.flush()

    log('== harvest macos dev start', B.utcnow())
    sw = B.sh(['/usr/bin/sw_vers']).stdout
    swd = {k.strip(): v.strip() for k, v in (l.split(':', 1) for l in sw.strip().splitlines() if ':' in l)}
    prod, build = swd.get('ProductVersion', '?'), swd.get('BuildVersion', '?')
    open(os.path.join(meta, 'os-release'), 'w').write(
        f'NAME="macOS"\nID=macos\nVERSION_ID="{prod}"\nVERSION="{prod}"\nBUILD_ID="{build}"\n'
        f'PRETTY_NAME="macOS {prod} ({build})"\nID_LIKE="darwin"\n')
    open(os.path.join(meta, 'uname'), 'w').write(B.sh(['/usr/bin/uname', '-a']).stdout)
    xbv = B.sh(['/usr/bin/xcodebuild', '-version']).stdout.strip()
    xsel = B.sh(['/usr/bin/xcode-select', '-p']).stdout.strip()
    clv = B.sh(['/usr/bin/clang', '--version']).stdout.strip().splitlines()[0] if True else ''
    kok = B.sh(['/usr/bin/swift', '--version']).stdout.strip()
    open(os.path.join(meta, 'pkgmgr'), 'w').write(
        'macOS development frame: Xcode toolchain (no package manager)\n'
        f'sw_vers: {prod} ({build})\nxcode-select -p: {xsel}\n{xbv}\n{clv}\n{kok}\n'
        f'CLT present: {os.path.isdir(CLT)}\nXcode present: {os.path.isdir("/Applications/Xcode.app")}\n')
    open(os.path.join(meta, 'mac_meta.json'), 'w').write(json.dumps({
        'xcode_select': xsel, 'xcodebuild': xbv, 'clang': clv, 'swift': kok,
        'dev_dirs': DEV_DIRS, 'man_sources': MAN_SOURCES, 'shim_prefix': SHIM_PREFIX}, indent=1))
    open(os.path.join(meta, 'forms.txt'), 'w').write('\n'.join(FORMS) + '\n')
    open(os.path.join(meta, 'started'), 'w').write(B.utcnow() + '\n')

    rows, skipped = census()
    log(f'census: {len(rows)} files in dev dirs + xcode_select shims')
    # codesign identity (owner) for every file
    cache = {}
    for r in rows:
        cs = B.codesign_info(r['real'])
        cache[r['path']] = cs

    byname, collisions = {}, []
    for r in rows:
        if r['name'] in byname:
            collisions.append({'name': r['name'], 'kept': byname[r['name']]['path'], 'other': r['path']})
            if r['path'].startswith(SHIM_DIR):
                continue           # the /usr/bin shim stays the entry point
        else:
            byname[r['name']] = r
    log(f'{len(byname)} unique names, {len(collisions)} collisions')

    def wtsv(path, rs):
        with open(path, 'w') as f:
            for r in rs:
                f.write(f"{r['path']}\t{r['name']}\t{r['real']}\t{r['inode']}\t{r['size']}\t{r['mode']}\n")
    kept = [byname[n] for n in sorted(byname)]
    wtsv(os.path.join(raw, 'programs_before.tsv'), kept)
    wtsv(os.path.join(raw, 'programs_after.tsv'), kept)
    with open(os.path.join(raw, 'owners.tsv'), 'w') as f:
        for r in kept:
            cs = cache[r['path']]
            ident = cs.get('identifier') or ''
            o = ident if ident else ('com.apple.platform' if cs.get('platform_identifier') else 'unsigned')
            f.write(f"{r['real']}\t{o}\n")
    with open(os.path.join(meta, 'source.tsv'), 'w') as f:
        for r in kept:
            f.write(f"{r['name']}\t{r['source']}\t{r['path']}\n")

    # ---- documentation trees: merge into one tar (first source wins) ----
    seen = {}
    src_counts = {}
    for sname, sdir in MAN_SOURCES:
        n = 0
        if os.path.isdir(sdir):
            for root, _dirs, files in os.walk(sdir):
                for fn in files:
                    if fn.startswith('._') or fn == '.DS_Store':
                        continue
                    rel = os.path.relpath(os.path.join(root, fn), sdir)
                    n += 1
                    if rel not in seen:
                        seen[rel] = os.path.join(root, fn)
        src_counts[sname] = n
    with open(os.path.join(meta, 'docs_sources.tsv'), 'w') as f:
        f.write('source\tdir\tfiles_in_tree\n')
        for sname, sdir in MAN_SOURCES:
            f.write(f'{sname}\t{sdir}\t{src_counts.get(sname, 0)}\n')
    outp = os.path.join(tardir, 'usr_share_man.tar')
    with tarfile.open(outp, 'w') as tf:
        for rel in sorted(seen):
            full = seen[rel]
            try:
                st = os.stat(full)
            except OSError:
                continue
            ti = tarfile.TarInfo(os.path.join('usr/share/man', rel))
            ti.size, ti.mtime, ti.mode, ti.type = st.st_size, int(st.st_mtime), 0o644, tarfile.REGTYPE
            try:
                with open(full, 'rb') as fh:
                    tf.addfile(ti, fh)
            except OSError:
                pass
    log(f'man tar: {len(seen)} pages merged from {src_counts} -> {outp} {os.path.getsize(outp)} B')

    # other Xcode share trees (doc / help / completions), when present
    tfs = {}
    for rel, tname, prefix in [(XC + '/usr/share/doc', 'usr_share_doc.tar', 'usr/share/doc'),
                               (XC + '/usr/share/bash-completion', 'usr_share_bash_completion.tar',
                                'usr/share/bash-completion'),
                               (TOOLCHAIN + '/usr/share/doc', 'usr_share_doc.tar', 'usr/share/doc'),
                               (CLT + '/usr/share/doc', 'usr_share_doc.tar', 'usr/share/doc')]:
        if tname is None or not os.path.isdir(rel):
            continue
        o = os.path.join(tardir, tname)
        if tname not in tfs:
            tfs[tname] = tarfile.open(o, 'w')
        tf = tfs[tname]
        n = 0
        for root, _d, files in os.walk(rel):
            for fn in sorted(files):
                full = os.path.join(root, fn)
                if not os.path.isfile(full):
                    continue
                st = os.stat(full)
                ti = tarfile.TarInfo(prefix + '/' + os.path.relpath(full, rel))
                ti.size, ti.mtime, ti.mode, ti.type = st.st_size, int(st.st_mtime), 0o644, tarfile.REGTYPE
                with open(full, 'rb') as fh:
                    tf.addfile(ti, fh)
                n += 1
        log('tar', rel, n, 'files ->', tname)
    for tf in tfs.values():
        tf.close()
        log('tar closed', tf.name, os.path.getsize(tf.name))

    # frame record for organize_dev.py (the host has no package manager: the frame is the Xcode
    # installation; "as shipped" doc counts = 0 because the baseline excludes the dev man trees)
    open(os.path.join(meta, 'docs_before.tsv'), 'w').write(
        'man1\t0\nman2\t0\nman3\t0\nman5\t0\nman7\t0\nman8\t0\n')
    open(os.path.join(meta, 'docs_before_total.txt'), 'w').write('0\n')
    open(os.path.join(meta, 'dev_frame.txt'), 'w').write(
        'family=macos\nimage=macOS 27.3.1 (host, native)\nframe=development\n'
        'matched_with=xcode-toolchain,clt,usr-bin-shims\n'
        'docs_packages=xcode-man,clt-man,sdk-man\n'
        'notes=Xcode 27.3 toolchain already on the host: CLT usr/bin + XcodeDefault.xctoolchain '
        'usr/bin + Xcode Developer usr/bin + the /usr/bin xcode_select shims (clang ld make git swift '
        'xcodebuild ...). Man pages: CLT usr/share/man, Xcode Developer usr/share/man, toolchain '
        'usr/share/man and the MacOSX SDK usr/share/man (man2 270, man3 11,533); the four trees are '
        'merged, first source wins. Apple ships no man2/man3 in /usr/share/man (the baseline system '
        'corpus has none); they exist only inside Xcode.app.\n')

    # ---- help sweep ----
    scratch_root = tempfile.mkdtemp(prefix='macdev-', dir=os.environ.get('TMPDIR', '/tmp'))
    use_sandbox = (not a.no_sandbox) and os.path.exists('/usr/bin/sandbox-exec')
    probe_env = {'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': LOCALE, 'LANG': LOCALE, 'MANPAGER': 'cat'}
    profile_fmt = ('(version 1)(allow default)(deny file-write*)(deny network*)'
                   '(allow file-write* (subpath "{root}"))' if use_sandbox else None)

    def one_probe(path, form, sdir, profile):
        out_p, err_p = os.path.join(sdir, 'stdout'), os.path.join(sdir, 'stderr')
        env = dict(probe_env); env['TMPDIR'] = sdir
        def pre():
            os.setsid()
            resource.setrlimit(resource.RLIMIT_FSIZE, (OUT_CAP, OUT_CAP))
            resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        argv = [path, form]
        if profile:
            argv = ['/usr/bin/sandbox-exec', '-p', profile] + argv
        timed_out = False
        with open(out_p, 'wb') as fo, open(err_p, 'wb') as fe:
            try:
                pr = subprocess.Popen(argv, cwd=sdir, env=env, stdin=subprocess.DEVNULL,
                                      stdout=fo, stderr=fe, preexec_fn=pre, close_fds=True)
            except OSError as e:
                fo.write(f'harvest: exec failed: {e}\n'.encode())
                return 126, False
            try:
                pr.wait(timeout=a.timeout)
            except subprocess.TimeoutExpired:
                timed_out = True
                try:
                    os.killpg(pr.pid, signal.SIGKILL)
                except Exception:
                    try:
                        pr.kill()
                    except Exception:
                        pass
                try:
                    pr.wait(timeout=3)
                except Exception:
                    pass
        rc = 124 if timed_out else pr.returncode
        if rc is not None and rc < 0:
            rc = 128 - rc
        return rc, timed_out

    def probe_program(prog):
        name, path = prog['name'], prog['path']
        hd = os.path.join(helpdir, name)
        if B.is_denied(name):
            return name, 'denied'
        if a.resume and os.path.isdir(hd) and len([f for f in os.listdir(hd) if f.endswith('.rc')]) >= len(FORMS):
            return name, 'resumed'
        os.makedirs(hd, exist_ok=True)
        sdir = tempfile.mkdtemp(prefix='p-', dir=scratch_root)
        profile = profile_fmt.format(root=sdir) if profile_fmt else None
        try:
            for i, form in enumerate(FORMS, 1):
                wd = os.path.join(sdir, 'w'); os.makedirs(wd, exist_ok=True)
                rc, _to = one_probe(path, form, wd, profile)
                for stream, sfx in (('stdout', '.out'), ('stderr', '.err')):
                    src = os.path.join(wd, stream)
                    dst = os.path.join(hd, f'{i}{sfx}')
                    try:
                        if os.path.exists(src):
                            data = open(src, 'rb').read(OUT_CAP)
                        else:
                            data = b''
                    except OSError:
                        data = b''
                    open(dst, 'wb').write(data)
                open(os.path.join(hd, f'{i}.rc'), 'w').write(f'{rc} {form}\n')
                shutil.rmtree(wd, ignore_errors=True)
        finally:
            shutil.rmtree(sdir, ignore_errors=True)
        return name, 'ok'

    progs = kept
    if a.only:
        keep = set(a.only.split(','))
        progs = [p for p in progs if p['name'] in keep]
    t0 = time.time()
    n = 0
    if not a.skip_help:
        with cf.ThreadPoolExecutor(max_workers=a.workers) as ex:
            futs = {ex.submit(probe_program, p): p['name'] for p in progs}
            for fut in cf.as_completed(futs):
                nm = futs[fut]
                try:
                    fut.result()
                except Exception as e:
                    log('ERROR', nm, repr(e))
                n += 1
                if n % 50 == 0:
                    log(f'help {n}/{len(progs)} {time.time()-t0:.0f}s')
    shutil.rmtree(scratch_root, ignore_errors=True)
    log(f'help sweep done: {n} programs x {len(FORMS)} forms in {time.time()-t0:.0f}s')
    open(os.path.join(meta, 'finished'), 'w').write(B.utcnow() + '\n')
    json.dump({'rows': len(rows), 'names': len(byname), 'collisions': collisions,
               'man_pages': len(seen), 'man_sources': src_counts,
               'help_programs': n, 'denied': sorted(p['name'] for p in progs if B.is_denied(p['name'])),
               'skipped': skipped[:50]}, open(os.path.join(meta, 'dev_meta.json'), 'w'), indent=1)
    log('== harvest macos dev done')


if __name__ == '__main__':
    main()
