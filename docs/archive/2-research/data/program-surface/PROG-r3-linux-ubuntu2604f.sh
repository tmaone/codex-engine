#!/bin/sh
# R-PROG-3 probe part 6 — per-package man-page shipping (installed packages), not per program.
set -u
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq >/dev/null 2>&1
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends manpages manpages-dev man-db info bash-completion gzip >/dev/null 2>&1
echo "== coreutils provider: $(dpkg -S /usr/bin/ls 2>&1 | head -1)"
echo "== /bin/ls size: $(ls -l /bin/ls | awk '{print $5}') ; ls --version: $(ls --version 2>&1 | head -1)"
echo "== installed packages: $(dpkg -l | grep -c '^ii')"
tot=0; withman=0; noman=''
for p in $(dpkg-query -W -f='${Package}\n' | sort); do
  tot=$((tot+1))
  if dpkg -L "$p" 2>/dev/null | grep -q '/man/man'; then withman=$((withman+1)); else noman="$noman $p"; fi
done
echo "== packages: $tot; shipping ≥1 man page: $withman"
echo "== packages without man: $(echo $noman | cut -d' ' -f1-30)"
echo "== packages shipping info: $(for p in $(dpkg-query -W -f='${Package}\n'); do dpkg -L $p 2>/dev/null | grep -q '/info/' && echo x; done | wc -l)"
echo "== packages shipping bash-completion: $(for p in $(dpkg-query -W -f='${Package}\n'); do dpkg -L $p 2>/dev/null | grep -q 'bash-completion/completions' && echo x; done | wc -l)"
echo "== /usr/share/doc files: $(find /usr/share/doc -type f | wc -l)"
