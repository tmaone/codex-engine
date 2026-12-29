#!/bin/sh
# R-PROG-8 licence-signal probe for gzip-compressed man trees (Debian/Fedora).
# Decompresses to stdout only; writes nothing. Counts matching LINES, not files.
MAN=${1:-/usr/share/man}
echo "man_root=$MAN"
echo "files=$(find $MAN -type f 2>/dev/null | wc -l)"
for pat in 'Copyright' 'Apple' 'GNU General Public License' 'GNU Free Documentation' 'permission is hereby granted' 'public domain' 'Public Domain' 'Redistribution' 'BSD' 'Apache License' 'SPDX'; do
  n=$(find $MAN -type f -name '*.gz' -exec gzip -dc {} + 2>/dev/null | grep -ci -- "$pat")
  echo "lines[$pat]=$n"
done
