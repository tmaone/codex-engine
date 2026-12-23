#!/bin/sh
# R-PROG-3 probe part 5 — Linux man coverage by basename, measured with man -w for each program.
set -u
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  manpages manpages-dev man-db info bash-completion zsh-common mandoc groff-base gzip coreutils findutils bash \
  >/dev/null 2>&1
mandb -c -q >/dev/null 2>&1
echo "== coreutils man pages: $(dpkg -L coreutils | grep -c '/man/')"
echo "== dpkg -S ls.1.gz: $(dpkg -S 'ls.1.gz' 2>&1 | head -2 | tr '\n' ' ')"
echo "== dpkg -L manpages (sample): $(dpkg -L manpages | sed -n 5,9p | tr '\n' ' ')"
echo "== man.REAL -w ls: $(/usr/bin/man.REAL -w ls 2>&1 | head -1)"
echo "== man.REAL -w cp: $(/usr/bin/man.REAL -w cp 2>&1 | head -1)"
echo "== man.REAL -w tar: $(/usr/bin/man.REAL -w tar 2>&1 | head -1)"
echo "== man.REAL -w grep: $(/usr/bin/man.REAL -w grep 2>&1 | head -1)"
echo "== man.REAL -k . entries: $(/usr/bin/man.REAL -k . 2>/dev/null | wc -l)"
( ls /bin /usr/bin /sbin /usr/sbin 2>/dev/null ) | sort -u > /tmp/bins.txt
echo "== unique program names: $(wc -l < /tmp/bins.txt)"
n=0; hit=0; miss=""
while read -r b; do
  n=$((n+1))
  if /usr/bin/man.REAL -w "$b" >/dev/null 2>&1; then hit=$((hit+1)); else miss="$miss $b"; fi
done < /tmp/bins.txt
echo "== programs: $n; with man page by basename (man -w): $hit"
echo "== missing (first 40): $(echo $miss | cut -d' ' -f1-40)"
echo "== bash-completion count: $(ls /usr/share/bash-completion/completions | wc -l)"
echo "== zsh completions: $(find /usr/share/zsh -type f | wc -l)"
echo "== info files: $(find /usr/share/info -type f | wc -l)"
echo "== /usr/share/doc files: $(find /usr/share/doc -type f | wc -l)"
echo "== mandoc version: $(mandoc -V 2>&1 | head -1)"
echo "== mandoc -T options: $(mandoc -T 2>&1 | head -2 | tr '\n' ' ')"
echo "== mandoc markdown on printf.3.gz: $(mandoc -T markdown /usr/share/man/man3/printf.3.gz 2>/dev/null | wc -c) bytes"
echo "== mandoc tree on printf.3.gz: $(mandoc -T tree /usr/share/man/man3/printf.3.gz 2>/dev/null | wc -c) bytes"
