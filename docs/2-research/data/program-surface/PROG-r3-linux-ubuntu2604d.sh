#!/bin/sh
# R-PROG-3/4 probe part 4 — plain Ubuntu 26.04 + unminimize, real man-db, real man pages.
set -u
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  manpages manpages-dev man-db info bash-completion zsh-common mandoc groff-base less gzip xz-utils \
  coreutils findutils bash >/dev/null 2>&1
echo "== man binaries: $(ls -l /usr/bin/man /usr/bin/man.REAL 2>&1 | awk '{print $5,$NF}' | tr '\n' ' ')"
echo "== man.REAL --version: $(/usr/bin/man.REAL --version 2>&1 | head -1)"
echo "== man.REAL -w ls: $(/usr/bin/man.REAL -w ls 2>&1 | head -1)"
echo "== man.REAL -w printf: $(/usr/bin/man.REAL -w printf 2>&1 | head -1)"
echo "== man.REAL -k .: $(/usr/bin/man.REAL -k . 2>/dev/null | wc -l)"
echo "== man.REAL whatis ls: $(whatis ls 2>&1 | head -1)"
echo "== man1 listing sample: $(ls /usr/share/man/man1 | head -12 | tr '\n' ' ')"
echo "== find ls page: $(find /usr/share/man -name 'ls.*' | head -3 | tr '\n' ' ')"
echo "== count entries: $(find /usr/share/man -type f -o -type l | wc -l)"
echo "== count files: $(find /usr/share/man -type f | wc -l); symlinks: $(find /usr/share/man -type l | wc -l)"
echo "== gz: $(find /usr/share/man -name '*.gz' | wc -l); plain: $(find /usr/share/man -type f ! -name '*.gz' | wc -l)"
echo "== ls.1 first line: $(zcat /usr/share/man/man1/ls.1.gz 2>/dev/null | head -1 | cut -c1-90)"
echo "== TH line: $(zcat /usr/share/man/man1/ls.1.gz 2>/dev/null | sed -n 1,3p | grep -c '^\.TH')"
echo "== mdoc share in man1 (400): $(for f in $(find /usr/share/man/man1 -name '*.gz' | head -400); do zcat $f | head -1 | grep -q '^\.Dd' && echo mdoc || echo man; done | sort | uniq -c | tr '\n' ' ')"
echo "== overstrike in groff -man: $(man.REAL -P cat ls 2>/dev/null | head -40 | grep -c $'\b.')"
echo "== man -P cat|col -b line 3: $(man.REAL -P cat ls 2>/dev/null | col -b | sed -n 3p | cut -c1-80)"
echo "== mandoc -T tree: $(mandoc -T tree /usr/share/man/man1/ls.1.gz 2>/dev/null | wc -c) bytes, first: $(mandoc -T tree /usr/share/man/man1/ls.1.gz 2>/dev/null | head -2 | tr '\n' ' ')"
echo "== mandoc -T lint: $(mandoc -T lint /usr/share/man/man1/ls.1.gz 2>&1 | wc -l) msgs: $(mandoc -T lint /usr/share/man/man1/ls.1.gz 2>&1 | head -2 | tr '\n' '|')"
echo "== mandoc -T json: $(mandoc -T json /usr/share/man/man1/ls.1.gz 2>&1 | head -c 120)"
echo "== mandoc -T markdown: $(mandoc -T markdown /usr/share/man/man1/ls.1.gz 2>/dev/null | head -c 120)"
echo "== info pages: $(ls /usr/share/info/*.gz | wc -l) top-level"
echo "== info dir index bytes: $(ls -l /usr/share/info/dir | awk '{print $5}')"
