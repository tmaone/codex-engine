# prep-dev-opensuse.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: opensuse/tumbleweed + patterns base + enhanced_base (baseline parity) + pattern
# devel_basis + git + cmake (+ gawk, which the harness needs and the baselne image lacks) +
# doc tooling (man, man-pages, man-pages-posix, info, bash-completion).
# rpm.install.excludedocs=yes is the vendor default -> overridden, else 0 man files land.
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=opensuse
image=opensuse/tumbleweed:latest
frame=development
matched_with=pattern:base pattern:enhanced_base pattern:devel_basis git cmake gawk
docs_packages=man man-pages man-pages-posix info bash-completion
notes=openSUSE Tumbleweed + base/enhanced_base (baseline frame) + devel_basis (gcc make binutils pkg-config glibc-devel) + git + cmake + gawk; rpm.install.excludedocs=no overridden and installed packages re-fetched so their docs land. man-pages-posix 2017a supplies man0p/1p/3p.
EOF
mkdir -p /etc/zypp/zypp.conf.d
printf '[main]\nrpm.install.excludedocs = no\n' > /etc/zypp/zypp.conf.d/99-docs.conf
zypper -n --gpg-auto-import-keys refresh
zypper -n install -y gawk >/dev/null 2>&1 || true
zypper -n install -y -t pattern base enhanced_base >/dev/null 2>&1 || true
zypper -n install -y -t pattern devel_basis || echo "PREP-FAIL: devel_basis"
zypper -n install -y git cmake gdb strace || echo "PREP-FAIL: dev packages"
zypper -n install -y man man-pages man-pages-posix info bash-completion || echo "PREP-WARN: doc packages"
PKGS=$(for p in $(rpm -qa --qf '%{NAME}\n'); do rpm -ql "$p" 2>/dev/null | grep -qE '^/usr/share/(man|doc|info|licenses|help)/' && echo "$p"; done)
[ -n "$PKGS" ] && zypper -n install -y -f --no-recommends $PKGS >/dev/null 2>&1 || true
: >"$R/meta/dev_packages.tsv"
for p in gcc gcc-c++ make binutils glibc-devel pkg-config git cmake gdb strace \
         man man-pages man-pages-posix info bash-completion; do
  v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
