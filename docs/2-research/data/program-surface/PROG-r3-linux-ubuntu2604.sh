#!/bin/sh
# R-PROG-3 probe — Ubuntu 26.04 documentation census, run inside `docker run --rm -i ubuntu:26.04 sh -s`.
# Installs the doc packages the base image strips (official images exclude man pages via
# /etc/dpkg/dpkg.cfg.d/excludes), then counts every documentation source.
set -u
echo "== os: $(. /etc/os-release; echo $PRETTY_NAME)"
echo "== dpkg excludes before: $(ls /etc/dpkg/dpkg.cfg.d/ 2>/dev/null | tr '\n' ' ')"
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  manpages manpages-dev man-db info bash-completion zsh-common manpages-posix coreutils findutils \
  >/dev/null 2>&1
echo "== apt rc=$?"
echo "== dpkg packages: $(dpkg -l | grep -c '^ii')"
echo "== man files: $(find /usr/share/man -type f | wc -l)"
echo "== man .gz: $(find /usr/share/man -type f -name '*.gz' | wc -l)"
echo "== man plain: $(find /usr/share/man -type f ! -name '*.gz' | wc -l)"
for d in /usr/share/man/man*; do [ -d "$d" ] && echo "   $(basename $d) $(ls $d | wc -l)"; done
echo "== man jp/other locales: $(ls -d /usr/share/man/*/ 2>/dev/null | wc -l) dirs -> $(ls -d /usr/share/man/*/ | tr '\n' ' ')"
echo "== info files: $(find /usr/share/info -type f | wc -l)"
echo "== info .gz: $(find /usr/share/info -type f -name '*.gz' | wc -l)"
echo "== info dir index: $(ls -l /usr/share/info/dir 2>/dev/null | awk '{print $5}') bytes"
echo "== bash-completion: $(ls /usr/share/bash-completion/completions 2>/dev/null | wc -l)"
echo "== zsh completions: $(find /usr/share/zsh -type f 2>/dev/null | wc -l)"
echo "== /usr/share/doc files: $(find /usr/share/doc -type f | wc -l)"
echo "== /usr/share/doc dirs: $(find /usr/share/doc -type d | wc -l)"
echo "== /usr/share/doc changelog*: $(find /usr/share/doc -name 'changelog*' | wc -l)"
echo "== /usr/share/doc copyright: $(find /usr/share/doc -name 'copyright' | wc -l)"
echo "== /usr/share/doc/HTML: $(find /usr/share/doc/HTML -type f 2>/dev/null | wc -l)"
echo "== /usr/share/help: $(find /usr/share/help -type f 2>/dev/null | wc -l)"
echo "== which: $(command -v man mandoc groff nroff col info whatis apropos dpkg 2>&1 | tr '\n' ' ')"
echo "== man --version: $(man --version 2>&1 | head -1)"
echo "== apropos entries after mandb: $(mandb -q >/dev/null 2>&1; man -k . 2>/dev/null | wc -l)"
# program surface: executables in the four standard dirs, unique basenames
( ls /bin /usr/bin /sbin /usr/sbin 2>/dev/null ) | sort -u > /tmp/bins.txt
echo "== unique names in /bin,/usr/bin,/sbin,/usr/sbin: $(wc -l < /tmp/bins.txt)"
find /usr/share/man -type f -printf '%f\n' | sed -E 's/\.(gz|bz2|xz)$//; s/\.[0-9][a-z0-9]*$//' | sort -u > /tmp/man.txt
echo "== unique man names: $(wc -l < /tmp/man.txt)"
echo "== programs with man by basename: $(comm -12 /tmp/bins.txt /tmp/man.txt | wc -l)"
echo "== bash-completion entries matching a program: $(ls /usr/share/bash-completion/completions | sort -u | comm -12 - /tmp/bins.txt | wc -l)"
# whatis coverage of the program set
mandb -q >/dev/null 2>&1
man -k . 2>/dev/null | cut -d' ' -f1 | sort -u > /tmp/whatis.txt
echo "== whatis names: $(wc -l < /tmp/whatis.txt)"
echo "== programs with whatis entry: $(comm -12 /tmp/bins.txt /tmp/whatis.txt | wc -l)"
# roff source availability
echo "== sample man page header: $(head -1 /usr/share/man/man1/ls.1.gz 2>/dev/null | cut -c1-120)"
