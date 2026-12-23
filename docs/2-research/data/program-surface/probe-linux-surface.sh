#!/bin/sh
# R-PROG-8 Linux program-surface probe. Runs inside a throw-away container.
# Read-only: lists files, counts, sizes. Writes nothing, installs nothing.
# Output: key=value lines (POSIX sh, busybox-compatible).

uniq_names() {
  # unique basenames across the four standard dirs
  { ls /bin /usr/bin /sbin /usr/sbin 2>/dev/null; } | sed 's/.*\///' | sort -u | wc -l
}
count_dir() { ls "$1" 2>/dev/null | wc -l; }
count_exec() { find "$1" -maxdepth 1 -type f -perm -111 2>/dev/null | wc -l; }
count_link() { find "$1" -maxdepth 1 -type l 2>/dev/null | wc -l; }

echo "os_release=$(tr '\n' ' ' < /etc/os-release 2>/dev/null | tr '"' ' ')"
for d in /bin /usr/bin /sbin /usr/sbin /usr/libexec /usr/local/bin; do
  tag=$(echo "$d" | tr '/' '_')
  echo "entries$tag=$(count_dir $d)"
  echo "exec$tag=$(count_exec $d)"
  echo "links$tag=$(count_link $d)"
done
echo "unique_basenames=$(uniq_names)"

# packages
if command -v dpkg >/dev/null 2>&1; then echo "packages=$(dpkg-query -f '${Package}\n' -W 2>/dev/null | wc -l)"; fi
if command -v rpm >/dev/null 2>&1; then echo "packages=$(rpm -qa 2>/dev/null | wc -l)"; fi
if command -v apk >/dev/null 2>&1; then echo "packages=$(apk info 2>/dev/null | wc -l)"; fi
if command -v pacman >/dev/null 2>&1; then echo "packages=$(pacman -Q 2>/dev/null | wc -l)"; fi

# man
echo "man_files=$(find /usr/share/man -type f 2>/dev/null | wc -l)"
echo "man_gz=$(find /usr/share/man -type f -name '*.gz' 2>/dev/null | wc -l)"
for s in 1 2 3 4 5 6 7 8 9; do
  echo "man${s}_files=$(find /usr/share/man/man${s}* -type f 2>/dev/null | wc -l)"
done
echo "man_sections_present=$(ls -d /usr/share/man/man* 2>/dev/null | tr '\n' ',')"
echo "man_gz_bytes=$(find /usr/share/man -type f -name '*.gz' -exec gzip -dc {} + 2>/dev/null | wc -c)"
echo "man_plain_bytes=$(find /usr/share/man -type f ! -name '*.gz' -exec cat {} + 2>/dev/null | wc -c)"
echo "man_dir_kb=$(du -sk /usr/share/man 2>/dev/null | cut -f1)"

# coverage: how many unique program names have a man page in section 1/8
cov=0; tot=0
for n in $( { ls /bin /usr/bin /sbin /usr/sbin 2>/dev/null; } | sed 's/.*\///' | sort -u ); do
  tot=$((tot+1))
  if [ -f "/usr/share/man/man1/$n.1" ] || [ -f "/usr/share/man/man1/$n.1.gz" ] || \
     [ -f "/usr/share/man/man8/$n.8" ] || [ -f "/usr/share/man/man8/$n.8.gz" ]; then
    cov=$((cov+1))
  fi
done
echo "names_total=$tot"
echo "names_with_man1_or_man8=$cov"

# other doc trees
echo "info_files=$(find /usr/share/info -type f 2>/dev/null | wc -l)"
echo "help_files=$(find /usr/share/help -type f 2>/dev/null | wc -l)"
echo "doc_files=$(find /usr/share/doc -type f 2>/dev/null | wc -l)"
echo "doc_pkg_dirs=$(ls -d /usr/share/doc/*/ 2>/dev/null | wc -l)"
echo "doc_bytes=$(find /usr/share/doc -type f -exec cat {} + 2>/dev/null | wc -c)"
echo "bash_completion=$(ls /usr/share/bash-completion/completions 2>/dev/null | wc -l)"
echo "zsh_completion=$(find /usr/share/zsh -type f 2>/dev/null | wc -l)"
echo "fish_completion=$(ls /usr/share/fish/vendor_completions.d 2>/dev/null | wc -l)"
echo "man_db_whatis=$(ls /var/cache/man/index.db 2>/dev/null | wc -l)"
echo "rootfs_kb=$(df -k / | tail -1 | awk '{print $2}')"
echo "usr_kb=$(du -sk /usr 2>/dev/null | cut -f1)"
