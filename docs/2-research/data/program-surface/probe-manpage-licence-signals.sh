#!/bin/sh
# R-PROG-8 licence-signal probe: how many man pages carry a copyright/licence stanza,
# by keyword. Read-only. Reads the raw roff source under /usr/share/man.
MAN=${1:-/usr/share/man}
total=$(find $MAN -type f 2>/dev/null | wc -l)
echo "man_root=$MAN"
echo "files=$total"
for pat in 'Copyright' 'opyright (c)' 'Apple' 'GNU General Public License' 'GNU Free Documentation' 'permission is hereby granted' 'Public Domain' 'public domain' 'Redistribution' 'BSD' 'Apache License' 'SPDX'; do
  n=$(grep -rl -- "$pat" $MAN 2>/dev/null | wc -l)
  echo "pat[$pat]=$n"
done
echo "--- sample headers ---"
f=$(find $MAN/man1 -type f 2>/dev/null | head -1)
echo "sample_file=$f"
head -30 "$f" 2>/dev/null | sed 's/\\f[BIRP]//g;s/\\-/-/g;s/^/  /' | head -20
