# prep-dev-fedora.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: fedora:45 + group 'standard' (baseline parity) + groups 'Development Tools' and
# 'Development Libraries' + git + cmake + python3-devel (+ gdb, strace) + dev documentation
# level (man-pages is the full man1..8 set; Fedora has no man-pages-posix, recorded).
sed -i 's/^tsflags=nodocs/#tsflags=nodocs/' /etc/dnf/dnf.conf
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=fedora
image=fedora:45
frame=development
matched_with=@standard @development-tools @development-libraries @c-development git cmake python3-devel gdb strace
docs_packages=man-db man-pages info bash-completion
notes=Fedora 45 base image + dnf groups standard (baseline parity), Development Tools, Development Libraries and c-development (spec sect 12.3 measured that @Development Tools ships no compiler - @c-development is the one that does) + git + cmake + python3-devel + gdb + strace; tsflags=nodocs cleared so every package keeps its man pages/info/doc; base packages reinstalled to restore their docs. Fedora 45 has no man-pages-posix package (recorded absent).
EOF
BASE=$(rpm -qa --qf '%{NAME}\n' | grep -v '^gpg-pubkey$' | sort -u)
dnf group install -y -q standard || echo "PREP-WARN: group standard"
dnf group install -y -q "Development Tools" "Development Libraries" || echo "PREP-FAIL: dev groups"
# the group set above ships make/binutils but no compiler on Fedora 45 (@Development Tools has no
# compiler, spec sect 12.3): install the compiler and the c-development members explicitly
dnf install -y -q gcc gcc-c++ autoconf automake libtool flex bison || echo "PREP-FAIL: compiler"
dnf install -y -q git cmake python3-devel gdb strace || echo "PREP-FAIL: dev packages"
dnf install -y -q man-db man-pages info bash-completion || echo "PREP-WARN: doc packages"
[ -n "$BASE" ] && dnf reinstall -y -q --skip-unavailable $BASE >/dev/null 2>&1 || true
: >"$R/meta/dev_packages.tsv"
for p in git cmake python3-devel gdb strace gcc gcc-c++ make binutils pkgconf-pkg-config \
         man-db man-pages info bash-completion man-pages-posix; do
  v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
