export DEBIAN_FRONTEND=noninteractive
# ubuntu:26.04 ships /etc/dpkg/dpkg.cfg.d/excludes, which drops /usr/share/man and
# /usr/share/doc from every package. The dataset needs that documentation, so drop the
# excludes, then reinstall the packages the base image already carried so their man
# pages, info and /usr/share/doc are restored.
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq
apt-get install -y -qq --no-install-recommends ubuntu-standard man-db manpages info bash-completion groff
BASE=$(dpkg-query -W -f='${Package}\t${Status}\n' | awk -F'\t' '$2=="install ok installed"{print $1}')
[ -n "$BASE" ] && apt-get install -y -qq --no-install-recommends --reinstall $BASE
