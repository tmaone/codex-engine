# prep-dev-arch.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: Arch Linux ARM + base-devel + git + cmake + python (+ pkgconf, gdb, strace) +
# man-db / man-pages / man-pages-posix (development doc level) / bash-completion.
# pacman 7's sandbox cannot run in a default Docker container -> --disable-sandbox.
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=arch
image=archlinuxarm (menci/archlinuxarm, base-devel image)
frame=development
matched_with=base-devel git cmake python pkgconf gdb strace
docs_packages=man-db man-pages man-pages-posix bash-completion
notes=Arch Linux ARM image (no official archlinux arm64 image; menci/archlinuxarm) + base-devel (gcc make binutils pkgconf ...) + git + cmake + python + gdb + strace; pacman -Syu --disable-sandbox. man-pages(-posix) give the full man2/man3/POSIX development level; Arch has no `info` package.
EOF
pacman -Syu --noconfirm --needed --disable-sandbox \
  base-devel git cmake python pkgconf gdb strace \
  || echo "PREP-FAIL: dev frame (pacman rc=$?)"
# doc packages one group at a time: `man-pages-posix` is not in the Arch Linux ARM repo and a single
# pacman call aborts the whole transaction when one target is missing (20.04.2026 run: man-db,
# man-pages and bash-completion were silently skipped because of it).
pacman -S --noconfirm --needed --disable-sandbox man-db man-pages bash-completion \
  || echo "PREP-WARN: doc packages (man-db man-pages bash-completion) failed"
pacman -S --noconfirm --needed --disable-sandbox man-pages-posix \
  || echo "PREP-WARN: man-pages-posix absent (Arch Linux ARM repo)"
: >"$R/meta/dev_packages.tsv"
for p in base-devel git cmake python pkgconf gdb strace gcc make binutils \
         man-db man-pages man-pages-posix bash-completion; do
  v=$(pacman -Q "$p" 2>/dev/null | awk '{print $2}')
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
