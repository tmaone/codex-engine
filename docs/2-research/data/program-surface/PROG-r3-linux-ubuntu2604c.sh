#!/bin/sh
# R-PROG-3/4 probe part 3 — real man-db after removing the minimized-image diversion.
set -u
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  manpages manpages-dev man-db info bash-completion zsh-common mandoc groff-base less \
  >/dev/null 2>&1
dpkg-divert --list /usr/bin/man 2>&1 | head -2
dpkg-divert --remove /usr/bin/man >/dev/null 2>&1
echo "== after diverter removal, man --version: $(man --version 2>&1 | head -1)"
mandb -c -q 2>&1 | tail -2
echo "== man -k . entries: $(man -k . 2>/dev/null | wc -l)"
echo "== whatis ls: $(whatis ls 2>&1 | head -1)"
echo "== man -w ls: $(man -w ls 2>&1)"
echo "== man -w printf: $(man -w printf 2>&1)"
echo "== man -w git: $(man -w git 2>&1)"
echo "== man -M /usr/share/man -w ls: $(man -M /usr/share/man -w ls 2>&1)"
echo "== man sections dirs: $(ls -d /usr/share/man/man* | tr '\n' ' ')"
echo "== manpage source: $(zcat /usr/share/man/man1/ls.1.gz 2>/dev/null | head -1 | cut -c1-100)"
echo "== ls.1g mdoc/mans: $(zcat /usr/share/man/man1/ls.1.gz 2>/dev/null | grep -cE '^\.(Dd|TH)')"
echo "== % mdoc vs man across man1: $(for f in $(find /usr/share/man/man1 -name '*.gz' | head -400); do zcat $f 2>/dev/null | head -1 | grep -q '^\.Dd' && echo mdoc || echo man; done | sort | uniq -c | tr '\n' ' ')"
echo "== overstrike bytes in man -P cat ls: $(man -P cat ls 2>/dev/null | head -40 | grep -c $'\b.')"
echo "== man -P cat | col -b first line: $(man -P cat ls 2>/dev/null | col -b | head -8 | tail -1 | cut -c1-80)"
echo "== mandoc -T utf8 ls.1 first line: $(mandoc -T utf8 /usr/share/man/man1/ls.1.gz 2>/dev/null | head -1 | cut -c1-80)"
echo "== mandoc -T tree ls.1 bytes: $(mandoc -T tree /usr/share/man/man1/ls.1.gz 2>/dev/null | wc -c)"
echo "== mandoc -T tree first 6 lines:"; mandoc -T tree /usr/share/man/man1/ls.1.gz 2>/dev/null | head -6
echo "== mandoc -T lint ls.1: $(mandoc -T lint /usr/share/man/man1/ls.1.gz 2>&1 | wc -l) messages"
echo "== mandoc -T lint sample: $(mandoc -T lint /usr/share/man/man1/ls.1.gz 2>&1 | head -2 | tr '\n' '|')"
echo "== info --version: $(info --version 2>&1 | head -1)"
echo "== groff --version: $(groff --version 2>&1 | head -1)"
