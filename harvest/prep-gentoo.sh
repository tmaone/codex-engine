# Gentoo stage3: no portage tree and no man pages.
# 1. Docker has no portage sandboxes -> disable them; prefer the official binhost (/etc/portage/binrepos.conf).
# 2. Fetch the ebuild snapshot (emerge-webrsync, daily snapshot tarball; faster than rsync).
# 3. Emerge the documentation set (full versions): man-pages, man-db (+groff deps), texinfo (info),
#    bash-completion; gentoolkit provides qfile for the harness' owner lookup.
echo 'FEATURES="-ipc-sandbox -pid-sandbox -network-sandbox -usersandbox -mount-sandbox -sandbox getbinpkg"' >> /etc/portage/make.conf
emerge-webrsync -q || echo "PREP-FAIL: emerge-webrsync"
emerge --quiet --noreplace --getbinpkg --binpkg-respect-use=n \
  sys-apps/man-pages sys-apps/man-db sys-apps/texinfo app-shells/bash-completion app-portage/gentoolkit \
  || echo "PREP-FAIL: emerge docs"
command -v qfile || echo "PREP-WARN: qfile missing (owners will be empty)"
