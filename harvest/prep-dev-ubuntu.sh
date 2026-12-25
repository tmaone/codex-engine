# prep-dev-ubuntu.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: ubuntu:26.04 base + ubuntu-standard (baseline parity) + build-essential + git + cmake +
# pkg-config + python3-dev + python3-pip (+ gdb, strace) + the dev documentation level
# (manpages-dev, manpages-posix-dev) + the doc tooling (man-db, manpages, info,
# bash-completion, groff).
export DEBIAN_FRONTEND=noninteractive
mkdir -p "$R/meta"
# documentation level BEFORE the frame install (as shipped)
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=ubuntu
image=ubuntu:26.04
frame=development
matched_with=ubuntu-standard build-essential git cmake pkg-config python3-dev python3-pip gdb strace
docs_packages=man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff
notes=Ubuntu 26.04 base image + ubuntu-standard (the baseline frame, for parity) + build-essential (gcc g++ make libc6-dev dpkg-dev) + git + cmake + pkg-config + python3-dev + python3-pip + gdb + strace; --no-install-recommends. Doc packages add the man2/man3/POSIX development level; /etc/dpkg/dpkg.cfg.d/excludes removed so dev packages keep their own man pages and /usr/share/doc.
EOF
# dpkg drops man/doc from every package while this file exists
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq
BASE=$(dpkg-query -W -f='${Package}\t${Status}\n' | awk -F'\t' '$2=="install ok installed"{print $1}')
# frame (must succeed)
apt-get install -y -qq --no-install-recommends \
  ubuntu-standard build-essential git cmake pkg-config python3-dev python3-pip gdb strace \
  || echo "PREP-FAIL: dev frame"
# documentation level + doc tooling (best effort: a missing POSIX package is recorded, not fatal)
apt-get install -y -qq --no-install-recommends \
  man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff \
  || echo "PREP-WARN: some doc packages missing (see dev_packages.tsv)"
# restore man/info/doc of the packages the image already carried (PRE-FRAME list)
[ -n "$BASE" ] && apt-get install -y -qq --no-install-recommends --reinstall $BASE >/dev/null 2>&1 || true
: >"$R/meta/dev_packages.tsv"
for p in ubuntu-standard build-essential gcc g++ make libc6-dev dpkg-dev git cmake pkg-config python3-dev python3-pip gdb strace \
         man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff; do
  v=$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null)
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
