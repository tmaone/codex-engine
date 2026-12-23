# The Tumbleweed image ships the vendor drop-in /usr/etc/zypp/zypp.conf.d/50-excludedocs.conf
# (rpm.install.excludedocs = yes): documentation is stripped at install. Override it so doc packages
# actually land their files, then re-fetch the already-installed packages that own documentation.
mkdir -p /etc/zypp/zypp.conf.d
printf '[main]\nrpm.install.excludedocs = no\n' > /etc/zypp/zypp.conf.d/99-docs.conf
zypper -n --gpg-auto-import-keys refresh
# gawk: the Tumbleweed base image ships no awk; the harness dedupe step needs it (also part of a full base install)
zypper -n install -y gawk
zypper -n install -y man man-pages bash-completion info
zypper -n install -y -t pattern base enhanced_base >/dev/null 2>&1 || true
# restore doc files of every installed package that owns documentation paths
PKGS=$(for p in $(rpm -qa --qf '%{NAME}\n'); do rpm -ql "$p" 2>/dev/null | grep -qE '^/usr/share/(man|doc|info|licenses|help)/' && echo "$p"; done)
[ -n "$PKGS" ] && zypper -n install -y -f --no-recommends $PKGS >/dev/null 2>&1
