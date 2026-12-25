# prep-dev-gentoo.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: gentoo/stage3 (gcc + binutils + make + python already in the stage3 toolchain) +
# dev-vcs/git + dev-build/cmake + dev-util/pkgconf + sys-debug/gdb (best effort) +
# documentation: sys-apps/man-pages(-posix), sys-apps/man-db, sys-apps/texinfo,
# app-shells/bash-completion, app-portage/gentoolkit (qfile for owner lookup).
# Docker has no portage sandboxes -> disabled; official binhost preferred. Timeboxed: emerge
# runs with a 20 min timeout; what did not land is recorded by dev_packages.tsv (absent).
# ACCEPT_LICENSE: sys-apps/man-pages-posix is licence-masked (`freedist`) in the default profile.
# gdb is dev-debug/gdb on current ::gentoo (sys-debug/gdb does not exist; a missing atom aborts
# the whole emerge transaction — the first run lost git/cmake/pkgconf to it).
printf 'ACCEPT_LICENSE="*"\n' >> /etc/portage/make.conf
echo 'FEATURES="-ipc-sandbox -pid-sandbox -network-sandbox -usersandbox -mount-sandbox -sandbox getbinpkg"' >> /etc/portage/make.conf
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=gentoo
image=gentoo/stage3:latest
frame=development
matched_with=stage3-toolchain dev-vcs/git dev-build/cmake dev-util/pkgconf dev-debug/gdb
docs_packages=sys-apps/man-pages sys-apps/man-pages-posix sys-apps/man-db sys-apps/texinfo app-shells/bash-completion app-portage/gentoolkit
notes=Gentoo stage3 (openrc profile; gcc, binutils, make, python are in the stage3 toolchain) + dev-vcs/git + dev-build/cmake + dev-util/pkgconf + dev-debug/gdb; emerge-webrsync for the portage tree, official binhost, ACCEPT_LICENSE=* (man-pages-posix is freedist-masked). man-pages(-posix) supply the man2/man3/POSIX development level; texinfo supplies GNU info.
EOF
emerge-webrsync -q || echo "PREP-FAIL: emerge-webrsync"
timeout 1500 emerge --quiet --noreplace --getbinpkg --binpkg-respect-use=n \
  dev-vcs/git dev-build/cmake dev-util/pkgconf dev-debug/gdb \
  || echo "PREP-FAIL: emerge dev frame (rc=$?)"
timeout 1500 emerge --quiet --noreplace --getbinpkg --binpkg-respect-use=n \
  sys-apps/man-pages sys-apps/man-pages-posix sys-apps/man-db sys-apps/texinfo \
  app-shells/bash-completion app-portage/gentoolkit \
  || echo "PREP-WARN: emerge docs (rc=$?)"
command -v qfile || echo "PREP-WARN: qfile missing (owners will be empty)"
: >"$R/meta/dev_packages.tsv"
for p in sys-devel/gcc sys-devel/binutils sys-devel/make dev-vcs/git dev-build/cmake dev-util/pkgconf sys-debug/gdb \
         sys-apps/man-pages sys-apps/man-pages-posix sys-apps/man-db sys-apps/texinfo app-shells/bash-completion app-portage/gentoolkit dev-lang/python; do
  v=$(portageq match / "=$p" 2>/dev/null | head -1)
  [ -n "$v" ] || v=$(basename "$(ls -d /var/db/pkg/$p-* 2>/dev/null | head -1)" 2>/dev/null)
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
