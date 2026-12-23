# fedora images set tsflags=nodocs in /etc/dnf/dnf.conf, which strips man pages, info and
# /usr/share/doc from every package. The dataset needs them: clear the flag, install the
# frame (group standard) + doc packages, then reinstall the packages that came with the
# image so their documentation lands too (--skip-unavailable leaves alone the few whose
# exact installed version is no longer in the repositories).
sed -i 's/^tsflags=nodocs/#tsflags=nodocs/' /etc/dnf/dnf.conf
dnf install -y -q man-db man-pages info bash-completion
dnf group install -y -q standard
BASE=$(rpm -qa --qf '%{NAME}\n' | grep -v '^gpg-pubkey$' | sort -u)
[ -n "$BASE" ] && dnf reinstall -y -q --skip-unavailable $BASE
