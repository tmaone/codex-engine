#!/bin/sh
# R-PROG-3 probe part 2 — man-db behaviour and doc restoration in a minimized Ubuntu image.
set -u
echo "== os: $(. /etc/os-release; echo $PRETTY_NAME)"
rm -f /etc/dpkg/dpkg.cfg.d/excludes
echo "== stub man: $(ls -l /usr/bin/man | awk '{print $1,$5,$NF}') $(file -b /usr/bin/man 2>/dev/null | cut -c1-80)"
echo "== dpkg -S /usr/bin/man: $(dpkg -S /usr/bin/man 2>&1 | head -1)"
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  manpages manpages-dev man-db info bash-completion zsh-common >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --reinstall --no-install-recommends \
  man-db coreutils findutils bash libc-bin dpkg apt >/dev/null 2>&1
echo "== man --version: $(man --version 2>&1 | head -1)"
echo "== man -w ls: $(man -w ls 2>&1 | head -1)"
echo "== man -w printf: $(man -w printf 2>&1 | head -1)"
mandb -c 2>&1 | tail -3
echo "== man -k .: $(man -k . 2>/dev/null | wc -l)"
echo "== whatis ls: $(whatis ls 2>&1 | head -1)"
echo "== man files (type f): $(find /usr/share/man -type f | wc -l)"
echo "== man entries (type f+l): $(find /usr/share/man \( -type f -o -type l \) | wc -l)"
echo "== man symlinks: $(find /usr/share/man -type l | wc -l)"
echo "== man1 entries: $(find /usr/share/man/man1 -maxdepth 1 \( -type f -o -type l \) | wc -l)"
echo "== /usr/share/doc files after reinstall: $(find /usr/share/doc -type f | wc -l)"
echo "== /usr/share/info files: $(find /usr/share/info -type f | wc -l)"
echo "== info top-level pages: $(ls /usr/share/info/*.gz 2>/dev/null | wc -l)"
echo "== bash-completion: $(ls /usr/share/bash-completion/completions | wc -l)"
echo "== zsh completions: $(find /usr/share/zsh -type f | wc -l)"
echo "== dpkg packages: $(dpkg -l | grep -c '^ii')"
echo "== dpkg -L manpages | wc: $(dpkg -L manpages | wc -l)"
echo "== dpkg -L coreutils man entries: $(dpkg -L coreutils | grep -c '/man/')"
echo "== apt show coreutils Description lines: $(apt-cache show coreutils | grep -c '^Description')"
s=$(apt-cache show coreutils | awk '/^Description-en:/{f=1} f{print} /^$/{if(f)exit}' | wc -c)
echo "== apt-cache show coreutils description bytes: $s"
