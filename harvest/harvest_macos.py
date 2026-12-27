#!/usr/bin/env python3
"""Program-surface harvest — macOS host (native), spec 22.

usage: harvest_macos.py <snapshot-dir> [--resume] [--workers N] [--no-sandbox]
                        [--skip-help] [--limit N] [--timeout S]

Writes <snap>/raw/... in the same layout as in_container.sh so organize.py can consume it:

  raw/meta/{os-release,osver.txt,sw_vers.txt,uname,started,finished,forms.txt,pkgmgr,
            whatis_lookup.txt,denylist.txt,excluded_dev.tsv,codesign_cache.json,mac_meta.json}
  raw/programs_before.tsv, raw/programs_after.tsv   (path name real dev:ino size mode)
  raw/owners.tsv                                    (real <TAB> owner)
  raw/tar/{usr_share_man,usr_share_doc,usr_share_zsh}.tar
  raw/help/<name>/{<i>.out,<i>.err,<i>.rc}          (one dir per program, resumable)

Scope (spec 22 §2): OS-default programs only. Excluded and recorded:
  * dev: real path under /Library/Developer/CommandLineTools or /Applications/Xcode.app, and
    Apple's xcode_select tool shims (/usr/bin/git, /usr/bin/clang, ... — signed
    com.apple.dt.xcode_select.tool-shim*; their real path is /usr/bin/<name> but they dispatch
    into the developer dir);
  * no GUI .app bundles, no user-installed prefixes (/opt/homebrew, /usr/local) are walked at all.

Help probe contract (R-PROG-10, spec 22 §4.4): absolute path, no shell, argv[0]=basename, env
allow-list only (PATH, LC_ALL, LANG, TMPDIR, MANPAGER), stdin /dev/null, scratch cwd, 1 s cap with
process-group kill, 256 KiB per-stream cap, deny list never invoked.  Additionally each probe runs
under a best-effort seatbelt profile (allow default; deny file-write*, network*; allow writes only
under the probe's scratch dir) — defence in depth, not a security boundary (2-R24).
"""
import argparse, datetime, fnmatch, json, os, re, resource, shutil, signal, subprocess, sys, tarfile, tempfile, time
import concurrent.futures as cf

# ---------------------------------------------------------------- constants

DIRS = ['/bin', '/sbin', '/usr/bin', '/usr/sbin', '/usr/libexec', '/System/Cryptexes/App/usr/bin']
LIBEXEC = '/usr/libexec'
CRYPTEX = '/System/Cryptexes/App/usr/bin'
DEV_ROOTS = ('/Library/Developer/CommandLineTools', '/Applications/Xcode.app')
SHIM_ID_PREFIX = 'com.apple.dt.xcode_select.'          # tool-shim-public / xtool-shim-public

FORMS = ['--help', '-h', '-help', '-?', '--usage', '-H', 'help', 'h', '?', 'usage']

OUT_CAP = 256 * 1024                                    # bytes per stream
TIMEOUT_S = 1.0

# 2-R76: a probe that timed out or died from a signal is a capture FAILURE, not help text.
# coreutils timeout(1) prints "timeout: the monitored command dumped core" on stderr when the
# child dies from a core-dumping signal; the shell adds "Segmentation fault" / "Aborted" /
# "Killed".  The stored capture must not carry it (the card builder would read it as the
# program's synopsis).  The capture is recorded empty with an <n>.failed marker instead.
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
WORKERS = 4
LOCALE = 'en_US.UTF-8'
LOCALE_FALLBACK = 'C'
ENV_KEYS = ['PATH', 'LC_ALL', 'LANG', 'TMPDIR', 'MANPAGER']
MANPAGER = 'cat'

# Deny list = the explicit list of the task/2-R24 contract + the measured R-PROG-10 P9 name classes
# + libexec/daemon entries whose --help is a system action.  Patterns are fnmatch over the basename.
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
DENY_NOTE = ('explicit task/2-R24 list + measured R-PROG-10 P9 classes + libexec system-action '
             'extras; patterns: ' + ' '.join(DENY_PATTERNS))


def is_denied(name):
    if name in DENY:
        return True
    return any(fnmatch.fnmatchcase(name, pat) for pat in DENY_PATTERNS)


# ---------------------------------------------------------------- helpers

def utcnow():
    return datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def codesign_info(path):
    """Parse `codesign -dv`.  Returns dict; never raises."""
    p = sh(['/usr/bin/codesign', '-dv', path])
    raw = (p.stderr or '') + (p.stdout or '')
    d = {'signed': False, 'identifier': None, 'format': None, 'flags': None,
         'platform_identifier': None, 'runtime_version': None, 'team_identifier': None,
         'authority': [], 'raw': raw.strip()}
    for line in raw.splitlines():
        if line.startswith('Identifier='):
            d['identifier'] = line.split('=', 1)[1].strip(); d['signed'] = True
        elif line.startswith('Format='):
            d['format'] = line.split('=', 1)[1].strip()
        elif line.startswith('CodeDirectory '):
            m = re.search(r'flags=(\S+)', line)
            if m:
                d['flags'] = m.group(1)
        elif line.startswith('Platform identifier='):
            d['platform_identifier'] = line.split('=', 1)[1].strip()
        elif line.startswith('Runtime Version='):
            d['runtime_version'] = line.split('=', 1)[1].strip()
        elif line.startswith('TeamIdentifier='):
            d['team_identifier'] = line.split('=', 1)[1].strip()
        elif line.startswith('Authority='):
            d['authority'].append(line.split('=', 1)[1].strip())
    return d


def owner_of(cs, path):
    """owners.tsv value: the codesign identifier for Apple platform-signed code, else 'unsigned'."""
    if cs.get('identifier'):
        return cs['identifier']
    if cs.get('platform_identifier'):
        return 'com.apple.platform'
    return 'unsigned'


def census():
    """Returns (rows, skipped) where rows = list of dicts sorted in DIRS order."""
    rows, skipped = [], []
    for d in DIRS:
        if not os.path.isdir(d):
            skipped.append({'dir': d, 'path': d, 'reason': 'dir-missing'})
            continue
        for name in sorted(os.listdir(d)):
            p = os.path.join(d, name)
            try:
                st = os.stat(p)                      # follows symlinks: real inode/size/mode
            except OSError as e:
                skipped.append({'dir': d, 'path': p, 'reason': f'stat:{e.strerror}'})
                continue
            import stat as stmod
            if not stmod.S_ISREG(st.st_mode):
                skipped.append({'dir': d, 'path': p, 'reason': 'not-regular'})
                continue
            if not (st.st_mode & 0o111):
                skipped.append({'dir': d, 'path': p, 'reason': 'not-executable'})
                continue
            real = os.path.realpath(p)
            rows.append({
                'path': p, 'name': name, 'real': real,
                'inode': f'{st.st_dev}:{st.st_ino}', 'dev': st.st_dev, 'ino': st.st_ino,
                'nlink': st.st_nlink, 'size': st.st_size, 'mode': oct(st.st_mode),
                'perm': oct(st.st_mode & 0o7777),
                'mtime': int(st.st_mtime),
                'symlink': os.path.islink(p),
            })
    return rows, skipped


# ---------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('snap')
    ap.add_argument('--resume', action='store_true', help='keep already-captured help dirs')
    ap.add_argument('--workers', type=int, default=WORKERS)
    ap.add_argument('--no-sandbox', action='store_true', help='skip the seatbelt wrapper')
    ap.add_argument('--skip-help', action='store_true')
    ap.add_argument('--limit', type=int, default=0, help='only N programs (testing)')
    ap.add_argument('--timeout', type=float, default=TIMEOUT_S)
    ap.add_argument('--only', default='', help='comma-separated names (testing)')
    args = ap.parse_args()

    snap = args.snap.rstrip('/')
    raw = os.path.join(snap, 'raw')
    meta = os.path.join(raw, 'meta')
    helpdir = os.path.join(raw, 'help')
    tardir = os.path.join(raw, 'tar')
    for d in (meta, helpdir, tardir):
        os.makedirs(d, exist_ok=True)

    logf = open(os.path.join(raw, 'harvest.log'), 'a')
    def log(*a):
        s = ' '.join(str(x) for x in a)
        print(f'[{utcnow()}] {s}', flush=True)
        logf.write(f'[{utcnow()}] {s}\n'); logf.flush()

    t_start = time.time()
    log(f'== harvest macos start {utcnow()} resume={args.resume} workers={args.workers} '
        f'sandbox={not args.no_sandbox} timeout={args.timeout}')

    # ---- 0. host identity -------------------------------------------------
    sw = sh(['/usr/bin/sw_vers']).stdout
    swd = {k.strip(): v.strip() for k, v in
           (l.split(':', 1) for l in sw.strip().splitlines() if ':' in l)}
    uname = sh(['/usr/bin/uname', '-a']).stdout.strip()
    prod = swd.get('ProductVersion', 'unknown')
    build = swd.get('BuildVersion', 'unknown')
    osrel = '\n'.join([
        'NAME="macOS"',
        'ID=macos',
        f'VERSION_ID="{prod}"',
        f'VERSION="{prod}"',
        f'BUILD_ID="{build}"',
        f'PRETTY_NAME="macOS {prod} ({build})"',
        'ID_LIKE="darwin"',
        '',
    ])
    open(os.path.join(meta, 'os-release'), 'w').write(osrel)
    open(os.path.join(meta, 'osver.txt'), 'w').write(f'macOS {prod} ({build})\n')
    open(os.path.join(meta, 'sw_vers.txt'), 'w').write(sw)
    open(os.path.join(meta, 'uname'), 'w').write(uname + '\n')
    # no package manager on the host: record what identity tools exist instead
    xsel = sh(['/usr/bin/xcode-select', '-p']).stdout.strip()
    open(os.path.join(meta, 'pkgmgr'), 'w').write(
        'macOS: no user package manager (Apple platform, sealed system volume)\n'
        f'sw_vers: {prod} ({build})\n'
        f'uname: {uname}\n'
        f'xcode-select -p: {xsel}\n'
        f'codesign: {sh(["/usr/bin/codesign", "--version"]).stdout.strip()}\n'
        f'clt installed: {os.path.isdir("/Library/Developer/CommandLineTools")}\n'
        f'xcode.app installed: {os.path.isdir("/Applications/Xcode.app")}\n')
    if not os.path.exists(os.path.join(meta, 'started')):        # keep the first run's start on resume
        open(os.path.join(meta, 'started'), 'w').write(utcnow() + '\n')

    # locale present?
    loc = LOCALE
    if sh(['/usr/bin/locale', '-a']).stdout.count(LOCALE.replace('UTF-8', 'UTF-8')) == 0:
        loc = LOCALE_FALLBACK
    log('locale', loc)

    # ---- 1. census --------------------------------------------------------
    rows, skipped = census()
    log(f'census: {len(rows)} executable regular files in {DIRS}; skipped {len(skipped)} entries')

    # codesign (cached across runs)
    cachep = os.path.join(meta, 'codesign_cache.json')
    cache = {}
    if os.path.exists(cachep):
        try:
            cache = json.load(open(cachep))
        except Exception:
            cache = {}
    todo = [r for r in rows if cache.get(r['path'], {}).get('_ino') != r['inode']]
    log(f'codesign: {len(rows) - len(todo)} cached, {len(todo)} to inspect')
    for r in todo:
        cs = codesign_info(r['real'])
        cs['_ino'] = r['inode']
        cache[r['path']] = cs
    json.dump(cache, open(cachep, 'w'))

    # ---- 2. classify: dev excluded, otherwise baseline --------------------
    included, excluded = [], []
    for r in rows:
        cs = cache[r['path']]
        ident = cs.get('identifier') or ''
        reason = None
        if r['real'].startswith(DEV_ROOTS) or any(r['real'] == d or r['real'].startswith(d + '/')
                                                 for d in DEV_ROOTS):
            reason = 'realpath-under-dev-dir'
        elif ident.startswith(SHIM_ID_PREFIX):
            reason = 'xcode_select-shim'
        if reason:
            r2 = dict(r); r2['reason'] = reason; r2['identifier'] = ident or None
            excluded.append(r2)
        else:
            included.append(r)

    # name collisions across dirs (first dir in DIRS order wins for the help probe)
    byname, collisions = {}, []
    for r in included:
        if r['name'] in byname:
            collisions.append({'name': r['name'], 'kept': byname[r['name']]['path'], 'other': r['path']})
        else:
            byname[r['name']] = r

    log(f'included {len(included)} programs ({len(byname)} names); excluded dev {len(excluded)}; '
        f'name collisions {len(collisions)}')

    # ---- 3. write census tables + owners ----------------------------------
    def write_tsv(path, rs):
        with open(path, 'w', encoding='utf-8') as f:
            for r in rs:
                f.write(f"{r['path']}\t{r['name']}\t{r['real']}\t{r['inode']}\t{r['size']}\t{r['mode']}\n")
    write_tsv(os.path.join(raw, 'programs_before.tsv'), included)
    write_tsv(os.path.join(raw, 'programs_after.tsv'), included)

    seen_real = {}
    with open(os.path.join(raw, 'owners.tsv'), 'w', encoding='utf-8') as f:
        for r in included:
            if r['real'] in seen_real:
                continue
            cs = cache[r['path']]
            o = owner_of(cs, r['real'])
            seen_real[r['real']] = o
            f.write(f"{r['real']}\t{o}\n")

    with open(os.path.join(meta, 'excluded_dev.tsv'), 'w', encoding='utf-8') as f:
        f.write('path\tname\treal\treason\tidentifier\tinode\tsize\n')
        for r in excluded:
            f.write(f"{r['path']}\t{r['name']}\t{r['real']}\t{r['reason']}\t"
                    f"{r['identifier'] or ''}\t{r['inode']}\t{r['size']}\n")

    # deny list as data (the resolved names present on the surface + the patterns)
    denied_names = sorted(n for n in byname if is_denied(n))
    with open(os.path.join(meta, 'denylist.txt'), 'w', encoding='utf-8') as f:
        f.write('# macOS never-invoke list (R-PROG-10), resolved against the harvested surface\n')
        f.write(f'# source: {DENY_NOTE}\n')
        for n in sorted(DENY):
            f.write(f'name\t{n}\n')
        for p in DENY_PATTERNS:
            f.write(f'pattern\t{p}\n')
        f.write('# --- matched on this surface ---\n')
        for n in denied_names:
            f.write(f'matched\t{n}\n')

    # ---- 4. static documentation corpora ----------------------------------
    # Python tar, not /usr/bin/tar: the corpus tars must carry every page as a regular file.
    # macOS man/ tree uses hardlinks and relative symlinks for alias pages (alias.1 -> builtins.1,
    # lastlog.5 -> utmp.5); a plain tar stores those as link members and organize.py (which extracts
    # only regular members) would drop 163 programs' only man page.  We dereference both.
    def make_tar(srcdir, outpath):
        with tarfile.open(outpath, 'w') as tf:
            for root, dirs, files in os.walk(srcdir):
                dirs.sort()
                relroot = os.path.relpath(root, '/')
                ti = tarfile.TarInfo(relroot)
                ti.type = tarfile.DIRTYPE
                ti.mode = 0o755
                tf.addfile(ti)
                for fn in sorted(files):
                    full = os.path.join(root, fn)
                    if not os.path.isfile(full):           # skip sockets/fifos/devices, broken links
                        continue
                    try:
                        st = os.stat(full)
                    except OSError:
                        continue
                    ti = tarfile.TarInfo(os.path.join(relroot, fn))
                    ti.size = st.st_size
                    ti.mtime = int(st.st_mtime)
                    ti.mode = st.st_mode & 0o777
                    ti.type = tarfile.REGTYPE
                    try:
                        with open(full, 'rb') as fh:
                            tf.addfile(ti, fh)
                    except OSError:
                        continue
                    files_added[0] += 1

    for rel, tname in [('usr/share/man', 'usr_share_man.tar'),
                       ('usr/share/doc', 'usr_share_doc.tar'),
                       ('usr/share/zsh', 'usr_share_zsh.tar'),
                       ('usr/share/help', 'usr_share_help.tar'),
                       ('usr/share/info', 'usr_share_info.tar'),
                       ('usr/share/bash-completion', 'usr_share_bash_completion.tar'),
                       ('usr/share/fish', 'usr_share_fish.tar')]:
        if os.path.isdir('/' + rel):
            outp = os.path.join(tardir, tname)
            files_added = [0]
            make_tar('/' + rel, outp)
            log(f'tar {rel} -> {tname} {files_added[0]} files, {os.path.getsize(outp)} B')

    # whatis / apropos lookup (macOS has no prebuilt whatis db: man -k scans and takes seconds).
    # MANPATH is pinned to /usr/share/man: the default manpath pulls user-installed shared prefixes
    # (Homebrew, ~/.local, the harness tool dirs) and the Xcode/CLT SDK man dirs, all out of scope.
    wp = os.path.join(meta, 'whatis_lookup.txt')
    wenv = {'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': loc, 'LANG': loc,
            'MANPAGER': MANPAGER, 'MANPATH': '/usr/share/man'}
    p = subprocess.run(['/usr/bin/man', '-k', '.'], capture_output=True, text=True, env=wenv)
    open(wp, 'w').write(p.stdout)
    open(os.path.join(meta, 'whatis_lookup.err'), 'w').write(p.stderr)
    open(os.path.join(meta, 'whatis'), 'w').write(p.stdout)      # organize.py -> os/man-index/whatis
    # same lookup under the default (inherited-env) manpath, for comparison only
    q = subprocess.run(['/usr/bin/man', '-k', '.'], capture_output=True, text=True,
                       env={'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': loc, 'LANG': loc,
                            'MANPAGER': MANPAGER})
    open(os.path.join(meta, 'whatis_lookup_default_manpath.txt'), 'w').write(q.stdout)
    log(f'whatis: man -k . rc={p.returncode} {len(p.stdout.splitlines())} lines '
        f'(MANPATH=/usr/share/man); default-manpath variant {len(q.stdout.splitlines())} lines')

    open(os.path.join(meta, 'forms.txt'), 'w').write('\n'.join(FORMS) + '\n')

    # ---- 5. help sweep ----------------------------------------------------
    scratch_root = tempfile.mkdtemp(prefix='machprobe-',
                                    dir=os.environ.get('TMPDIR', '/Users/mds/.hermes/cache/scratch'))
    use_sandbox = (not args.no_sandbox) and os.path.exists('/usr/bin/sandbox-exec')

    probe_env = {'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'LC_ALL': loc, 'LANG': loc,
                 'MANPAGER': MANPAGER}

    if use_sandbox:
        # writes allowed only under the probe scratch dir; network denied
        profile_fmt = ('(version 1)(allow default)(deny file-write*)(deny network*)'
                       '(allow file-write* (subpath "{root}"))')
    else:
        profile_fmt = None

    def one_probe(path, form, sdir, profile):
        out_p = os.path.join(sdir, 'stdout')
        err_p = os.path.join(sdir, 'stderr')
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
                pr.wait(timeout=args.timeout)
            except subprocess.TimeoutExpired:
                timed_out = True
                # kill the whole process group; a program that changed uid (setuid helper)
                # makes killpg EPERM — record it as timed out and move on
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
            rc = 128 - rc            # -25 (SIGXFSZ) -> 153
        return rc, timed_out

    def probe_program(prog):
        name, path = prog['name'], prog['path']
        hd = os.path.join(helpdir, name)
        done = os.path.join(hd, '.done')
        if args.resume and os.path.exists(done):
            return name, 'skipped'
        if os.path.isdir(hd) and not args.resume:
            shutil.rmtree(hd)
        os.makedirs(hd, exist_ok=True)
        sdir = tempfile.mkdtemp(prefix='p-', dir=scratch_root)
        profile = profile_fmt.format(root=sdir) if profile_fmt else None
        n_to = 0
        try:
            for i, form in enumerate(FORMS, 1):
                wd = os.path.join(sdir, 'w')
                os.makedirs(wd, exist_ok=True)
                rc, to = one_probe(path, form, wd, profile)
                if to:
                    n_to += 1
                for stream, suffix in (('stdout', '.out'), ('stderr', '.err')):
                    src = os.path.join(wd, stream)
                    dst = os.path.join(hd, f'{i}{suffix}')
                    try:
                        if os.path.exists(src):
                            sz = os.path.getsize(src)
                            if sz > OUT_CAP:
                                with open(src, 'rb') as fi, open(dst, 'wb') as fo:
                                    fo.write(fi.read(OUT_CAP))
                            else:
                                shutil.copyfile(src, dst)
                        else:
                            open(dst, 'wb').write(b'')
                    except OSError:
                        open(dst, 'wb').write(b'')
                # 2-R76: a failed capture (timeout / signal death / harness message) is stored
                # as an empty capture with a <n>.failed marker — never as help text.
                out_p2 = os.path.join(hd, f'{i}.out')
                err_p2 = os.path.join(hd, f'{i}.err')
                try:
                    ob = open(out_p2, 'rb').read() if os.path.exists(out_p2) else b''
                    eb = open(err_p2, 'rb').read() if os.path.exists(err_p2) else b''
                except OSError:
                    ob, eb = b'', b''
                if capture_failed(rc, ob, eb):
                    open(out_p2, 'wb').write(b'')
                    open(err_p2, 'wb').write(b'')
                    open(os.path.join(hd, f'{i}.failed'), 'w').write(
                        f'capture-failed rc={rc} (signal/timeout or failure text; 2-R76)\n')
                open(os.path.join(hd, f'{i}.rc'), 'w').write(f'{rc} {form}\n')
                shutil.rmtree(wd, ignore_errors=True)
        finally:
            shutil.rmtree(sdir, ignore_errors=True)
        open(done, 'w').write(utcnow() + '\n')
        return name, f'ok timeouts={n_to}'

    progs = [byname[n] for n in sorted(byname)]
    if args.only:
        keep = set(args.only.split(','))
        progs = [p for p in progs if p['name'] in keep]
    if args.limit:
        progs = progs[:args.limit]
    to_probe = [p for p in progs if not is_denied(p['name'])]
    log(f'help sweep: {len(progs)} programs, {len(progs) - len(to_probe)} denied, '
        f'{len(to_probe)} to probe x {len(FORMS)} forms, workers={args.workers}')

    t_help = time.time()
    n_done = n_skip = 0
    if not args.skip_help:
        with cf.ThreadPoolExecutor(max_workers=args.workers) as ex:
            futs = {ex.submit(probe_program, p): p['name'] for p in to_probe}
            for fut in cf.as_completed(futs):
                nm = futs[fut]
                try:
                    _, st = fut.result()
                except Exception as e:
                    st = f'error {e!r}'
                    import traceback
                    log('ERROR', nm, st, traceback.format_exc().strip().splitlines()[-3:])
                if st == 'skipped':
                    n_skip += 1
                else:
                    n_done += 1
                if (n_done + n_skip) % 100 == 0:
                    el = time.time() - t_help
                    log(f'help: {n_done + n_skip}/{len(to_probe)} ({n_done} captured, {n_skip} resumed-skip) '
                        f'{el:.0f}s elapsed')
    shutil.rmtree(scratch_root, ignore_errors=True)
    help_secs = time.time() - t_help
    histp = os.path.join(meta, 'run_history.jsonl')
    with open(histp, 'a') as f:
        f.write(json.dumps({'finished': utcnow(), 'resume': args.resume, 'captured': n_done,
                            'skipped': n_skip, 'help_sweep_seconds': round(help_secs, 1)}) + '\n')
    help_total = 0.0
    for line in open(histp):
        try:
            e = json.loads(line)
        except Exception:
            continue
        if e.get('captured', 0) > 0:          # resumable runs that captured nothing are bookkeeping only
            help_total += e.get('help_sweep_seconds', 0)
    log(f'help sweep done: captured {n_done}, skipped {n_skip}, {help_secs:.1f}s '
        f'(all runs {help_total:.1f}s)')

    # ---- 6. mac_meta.json -------------------------------------------------
    def help_summary(name):
        hd = os.path.join(helpdir, name)
        if not os.path.isdir(hd):
            return None
        s = {'forms': 0, 'timeouts': 0, 'nonempty_out': 0, 'bytes': 0, 'complete': False}
        for i, form in enumerate(FORMS, 1):
            rcp = os.path.join(hd, f'{i}.rc')
            if not os.path.exists(rcp):
                continue
            s['forms'] += 1
            txt = open(rcp).read().split()
            if txt and txt[0] == '124':
                s['timeouts'] += 1
            op, ep = os.path.join(hd, f'{i}.out'), os.path.join(hd, f'{i}.err')
            so = os.path.getsize(op) if os.path.exists(op) else 0
            se = os.path.getsize(ep) if os.path.exists(ep) else 0
            if so > 0:
                s['nonempty_out'] += 1
            s['bytes'] += so + se
        s['complete'] = os.path.exists(os.path.join(hd, '.done'))
        return s

    programs_meta = {}
    for r in included:
        cs = cache[r['path']]
        name = r['name']
        if name in programs_meta:          # collision: only the first-path record is probed
            programs_meta[name]['paths'].append(r['path'])
            if r['path'] not in programs_meta[name]['paths']:
                pass
            continue
        owner = owner_of(cs, r['real'])
        in_path = r['path'].split('/')[1] in ('bin', 'sbin') or r['path'].startswith(('/usr/bin/', '/usr/sbin/'))
        cls = 'system-internal' if r['path'].startswith(LIBEXEC + '/') else 'user-facing'
        tags = ['dev:apple-platform-signed'] if cs.get('identifier') else ['dev:unsigned-script']
        if r['path'].startswith(CRYPTEX + '/'):
            tags.append('cryptex:app')
        if r['symlink']:
            tags.append('symlink')
        programs_meta[name] = {
            'name': name, 'paths': [r['path']], 'path': r['path'], 'real_path': r['real'],
            'inode': r['inode'], 'nlink': r['nlink'], 'size': r['size'], 'mode': r['mode'],
            'perm': r['perm'], 'class': cls, 'in_path': in_path, 'owner': owner,
            'dev_tags': tags, 'denied': is_denied(name),
            'deny_reason': DENY_NOTE if is_denied(name) else None,
            'signature': {k: cs.get(k) for k in ('signed', 'identifier', 'format', 'flags',
                                                 'platform_identifier', 'runtime_version',
                                                 'team_identifier', 'authority')},
            'codesign_raw': cs.get('raw'),
            'help': help_summary(name),
        }

    counts = {
        'census_rows': len(rows),
        'programs_total': len(included),
        'programs_unique_names': len(byname),
        'excluded_dev': len(excluded),
        'excluded_dev_by_reason': {
            'xcode_select-shim': sum(1 for r in excluded if r['reason'] == 'xcode_select-shim'),
            'realpath-under-dev-dir': sum(1 for r in excluded if r['reason'] == 'realpath-under-dev-dir'),
        },
        'denied_names': len(denied_names),
        'help_dirs': sum(1 for n in byname if os.path.isdir(os.path.join(helpdir, n))),
        'by_dir': {d: sum(1 for r in included if os.path.dirname(r['path']) == d) for d in DIRS},
        'owner_classes': {},
    }
    oc = {}
    for n, m in programs_meta.items():
        k = 'apple-platform-signed' if m['signature']['signed'] else 'unsigned'
        oc[k] = oc.get(k, 0) + 1
    counts['owner_classes'] = oc

    # inode alias groups (hardlinks / symlinks to the same binary)
    ino_groups = {}
    for r in included:
        ino_groups.setdefault(r['inode'], []).append(r['name'])
    aliases = {k: sorted(v) for k, v in ino_groups.items() if len(v) > 1}

    mac_meta = {
        'generated': utcnow(),
        'host': {'sw_vers': swd, 'uname': uname, 'arch': os.uname().machine,
                 'python': sys.version.split()[0]},
        'scope_rule': 'spec 22 §2: OS-default programs; dev (CLT/Xcode) and GUI bundles and '
                      'user-installed prefixes excluded',
        'harvest': {
            'forms': FORMS, 'timeout_s': args.timeout, 'locale': loc,
            'env': probe_env, 'env_keys': ENV_KEYS, 'stdin': '/dev/null',
            'cwd': 'per-probe scratch dir (removed after the probe)',
            'output_cap_bytes': OUT_CAP,
            'sandbox': ('sandbox-exec: ' + profile_fmt) if use_sandbox else None,
            'sandbox_note': 'seatbelt is defence in depth, not a boundary (2-R24); deprecated since 2017',
            'denylist': sorted(DENY), 'denylist_patterns': DENY_PATTERNS,
            'denylist_source': DENY_NOTE,
            'denied_here': denied_names,
            'dirs': DIRS,
            'help_sweep_seconds': round(help_total, 1),
            'help_sweep_seconds_last_run': round(help_secs, 1),
            'run_history': os.path.join(meta, 'run_history.jsonl'),
        },
        'counts': counts,
        'excluded_dev': [{k: r[k] for k in ('path', 'name', 'real', 'reason', 'inode', 'size')} |
                         {'identifier': r['identifier']} for r in excluded],
        'skipped_entries': skipped,
        'name_collisions': collisions,
        'inode_aliases': aliases,
        'programs': programs_meta,
    }
    json.dump(mac_meta, open(os.path.join(meta, 'mac_meta.json'), 'w'), indent=1)

    open(os.path.join(meta, 'finished'), 'w').write(utcnow() + '\n')
    el = time.time() - t_start
    log(f'== harvest macos done: {len(included)} programs, {len(excluded)} dev excluded, '
        f'{counts["denied_names"]} denied, help {help_secs:.0f}s, total {el:.0f}s')


if __name__ == '__main__':
    main()
