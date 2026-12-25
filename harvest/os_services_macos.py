#!/usr/bin/env python3
"""2-R49 — macOS host capture of the OS-services / system-configuration landscape.

usage: harvest/os_services_macos.py <snapshot-dir>

Writes the same raw layout the container script produces (`os_services_in_container.sh`):
  meta/ (os-release equivalent, tools), units/units.tar (launchd plists + /etc/launchd trees),
  enum/ (launchctl print system, launchctl list, defaults domains, print-disabled),
  knobs/ (sysctl -a, boot-args, udev equivalent = launchd), cron/, etc/etc-tree.tsv + files/.
Read-only, no sudo, no mutating command; capped output (256 KiB per file).
"""
import hashlib, json, os, plistlib, shutil, subprocess, sys, tarfile, time

CAP = 262144


def run(cmd, out):
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=120)
        data = (p.stdout or b'')[:CAP]
        with open(out, 'wb') as f:
            f.write(data)
            f.write(b'\nexit=%d\n' % p.returncode)
    except Exception as e:  # noqa: BLE001
        with open(out, 'wb') as f:
            f.write(('error: %s\n' % e).encode())


def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


RESTRICTED = ('/shadow', '/gshadow', '/opasswd', '.key', '.pem', 'id_rsa', 'id_ed25519',
              '.keytab', '/ssh_host_', '/ssl/private/')


def main():
    snap = os.path.abspath(sys.argv[1])
    out = os.path.join(snap, 'raw')
    for sub in ('meta', 'units', 'enum', 'knobs', 'cron', 'etc/files'):
        os.makedirs(os.path.join(out, sub), exist_ok=True)

    # ---- meta
    open(os.path.join(out, 'meta', 'family.txt'), 'w').write('macos\n')
    run(['uname', '-a'], os.path.join(out, 'meta', 'uname.txt'))
    run(['sw_vers'], os.path.join(out, 'meta', 'os-release'))
    tools = []
    for t in ('launchctl', 'launchd', 'defaults', 'plutil', 'sysctl', 'nvram', 'csrutil',
              'scutil', 'pmset', 'systemsetup', 'spctl', 'crontab', 'at', 'systemctl',
              'networksetup', 'softwareupdate', 'tmutil', 'dscl'):
        p = shutil.which(t) or ('/bin/' + t if os.path.exists('/bin/' + t) else
                               ('/usr/sbin/' + t if os.path.exists('/usr/sbin/' + t) else None))
        tools.append('%s\t%s\t%s' % (t, 'present' if p else 'absent', p or ''))
    open(os.path.join(out, 'meta', 'tools.txt'), 'w').write('\n'.join(tools) + '\n')

    # ---- launchd plists: tar the five dirs (symlinks preserved)
    dirs = ['System/Library/LaunchDaemons', 'System/Library/LaunchAgents',
            'Library/LaunchDaemons', 'Library/LaunchAgents',
            os.path.expanduser('~/Library/LaunchAgents').lstrip('/'),
            'etc/cron.d', 'etc/periodic', 'etc/launchd.conf', 'etc/mach_init.d',
            'etc/emond.d', 'etc/asl']
    dirs = [d for d in dirs if os.path.exists('/' + d)]
    tarp = os.path.join(out, 'units', 'units.tar')
    with tarfile.open(tarp, 'w') as tf:
        for d in dirs:
            for name in sorted(os.listdir('/' + d)):
                full = os.path.join('/', d, name)
                try:
                    tf.add(full, arcname=os.path.join(d, name), recursive=True)
                except OSError:
                    pass
    open(os.path.join(out, 'units', 'dirs.txt'), 'w').write('\n'.join(dirs) + '\n')
    listing = []
    for d in dirs:
        for name in sorted(os.listdir('/' + d)):
            listing.append(os.path.join('/', d, name))
    open(os.path.join(out, 'units', 'listing.txt'), 'w').write('\n'.join(listing) + '\n')
    open(os.path.join(out, 'units', 'tar.err'), 'w').write('')

    # ---- enumerators (dynamic; T2-class, stamped)
    run(['launchctl', 'print', 'system'], os.path.join(out, 'enum', 'launchctl-print-system.txt'))
    run(['launchctl', 'list'], os.path.join(out, 'enum', 'launchctl-list.txt'))
    run(['launchctl', 'print-disabled', 'system'], os.path.join(out, 'enum', 'launchctl-print-disabled-system.txt'))
    run(['defaults', 'domains'], os.path.join(out, 'enum', 'defaults-domains.txt'))
    run(['launchctl', 'version'], os.path.join(out, 'enum', 'launchctl-version.txt'))
    run(['csrutil', 'status'], os.path.join(out, 'enum', 'csrutil-status.txt'))
    run(['spctl', '--status'], os.path.join(out, 'enum', 'spctl-status.txt'))

    # ---- knobs
    run(['sysctl', '-a'], os.path.join(out, 'knobs', 'sysctl-a.txt'))
    run(['nvram', 'boot-args'], os.path.join(out, 'knobs', 'nvram-boot-args.txt'))
    run(['pmset', '-g'], os.path.join(out, 'knobs', 'pmset-g.txt'))
    run(['scutil', '--get', 'ComputerName'], os.path.join(out, 'knobs', 'scutil-computername.txt'))
    for f in ('/etc/sysctl.conf', '/etc/security/limits.conf'):
        if os.path.exists(f):
            shutil.copyfile(f, os.path.join(out, 'knobs', os.path.basename(f)))
    # macOS has no udev/modprobe: record the analogues (kexts / drivers)
    run(['kmutil', 'showloaded'], os.path.join(out, 'knobs', 'kmutil-showloaded.txt'))

    # ---- cron / at
    for f in ('/etc/crontab', '/etc/at.allow', '/etc/at.deny'):
        if os.path.exists(f):
            shutil.copyfile(f, os.path.join(out, 'cron', os.path.basename(f)))
    if os.path.isdir('/var/at/tabs'):
        try:
            names = sorted(os.listdir('/var/at/tabs'))
            open(os.path.join(out, 'cron', 'at-tabs-listing.txt'), 'w').write('\n'.join(names) + '\n')
        except OSError as e:
            open(os.path.join(out, 'cron', 'at-tabs-listing.txt'), 'w').write('restricted: %s\n' % e)
    run(['crontab', '-l'], os.path.join(out, 'cron', 'crontab-user.txt'))

    # ---- /etc tree inventory (hash only for restricted)
    tsv = open(os.path.join(out, 'etc', 'etc-tree.tsv'), 'w')
    ndirs = []
    for root, dnames, fnames in os.walk('/etc', followlinks=False):
        if root == '/etc':
            ndirs = sorted(dnames)
        for fn in sorted(fnames):
            full = os.path.join(root, fn)
            try:
                st = os.lstat(full)
            except OSError:
                continue
            restricted = 1 if any(r in full for r in RESTRICTED) else 0
            if os.path.islink(full):
                try:
                    tgt = os.readlink(full)
                except OSError:
                    tgt = ''
                tsv.write('%s\tl\t0\t0\t0\t-\t%d\t%s\n' % (full, restricted, tgt))
                continue
            if not os.path.isfile(full):
                continue
            try:
                h = sha256(full)
            except OSError:
                continue
            tsv.write('%s\tf\t%d\t%d\t%o\t%s\t%d\t\n' % (full, st.st_size, int(st.st_mtime),
                                                         st.st_mode & 0o777, h, restricted))
            if not restricted and st.st_size <= 65536:
                dst = os.path.join(out, 'etc', 'files', full.lstrip('/'))
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                try:
                    shutil.copyfile(full, dst)
                except OSError:
                    pass
    tsv.close()
    open(os.path.join(out, 'etc', 'etc-dirs.txt'), 'w').write('\n'.join('/etc/' + d for d in ndirs) + '\n')
    open(os.path.join(out, 'meta', 'finished'), 'w').write('captured %s\n' % time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()))
    print('macOS capture ok ->', out)


if __name__ == '__main__':
    main()
