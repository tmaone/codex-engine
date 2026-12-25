# prep-dev-debian.sh — development frame (2-R48), sourced by in_container.sh (POSIX sh).
# Frame: debian:13 base + standard task (baseline parity) + build-essential + git + cmake +
# pkg-config + python3-dev + python3-pip (+ gdb, strace) + dev documentation level
# (manpages-dev; manpages-posix is not in trixie, recorded) + doc tooling.
export DEBIAN_FRONTEND=noninteractive
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=debian
image=debian:13
frame=development
matched_with=standard-task build-essential git cmake pkg-config python3-dev python3-pip gdb strace
docs_packages=man-db manpages manpages-dev info bash-completion groff
notes=Debian 13 (trixie) base image + tasksel standard (the baseline frame) + build-essential + git + cmake + pkg-config + python3-dev + python3-pip + gdb + strace; --no-install-recommends. manpages-dev supplies man2/man3; Debian 13 has no manpages-posix package (recorded absent).
EOF
apt-get update -qq
BASE=$(dpkg-query -W -f='${Package}\t${Status}\n' | awk -F'\t' '$2=="install ok installed"{print $1}')
apt-get install -y -qq --no-install-recommends tasksel >/dev/null 2>&1 || true
tasksel --task-packages standard 2>/dev/null | xargs -r apt-get install -y -qq --no-install-recommends || true
apt-get install -y -qq --no-install-recommends \
  build-essential git cmake pkg-config python3-dev python3-pip gdb strace || echo "PREP-FAIL: dev frame"
apt-get install -y -qq --no-install-recommends \
  man-db manpages manpages-dev info bash-completion groff || echo "PREP-WARN: some doc packages missing"
[ -n "$BASE" ] && apt-get install -y -qq --no-install-recommends --reinstall $BASE >/dev/null 2>&1 || true
: >"$R/meta/dev_packages.tsv"
for p in build-essential gcc g++ make libc6-dev dpkg-dev git cmake pkg-config python3-dev python3-pip gdb strace \
         man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff; do
  v=$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null)
  printf '%s\t%s\n' "$p" "${v:-absent}" >>"$R/meta/dev_packages.tsv"
done
