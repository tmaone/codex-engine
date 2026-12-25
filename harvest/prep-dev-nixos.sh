# prep-dev-nixos.sh — NixOS development frame (2-R48), sourced by in_container.sh (POSIX sh).
#
# Route (same as the baseline prep-nixos.sh): nixos/nix:latest + a NixOS "base system" profile
# built with ONE `nix-env -iA` call from the image's nixpkgs channel (a second call fails with
# "bad meta.outputsToInstall" in this nix/nixpkgs pair).  The image has no /etc/os-release, no
# /usr/bin, no /run/current-system; the default profile is a buildEnv symlink farm into /nix/store.
#
# FRAME = the baseline NixOS frame (environment.corePackages + defaultPackages + the network
# corePackages) + the development frame (gcc, gnumake, binutils, cmake, git, pkg-config, python3,
# gdb) + the doc packages (man-pages, man-pages-posix, texinfoInteractive, bash-completion, zsh,
# fish), all in the one call.  added_for_docs is decided by package ownership (store path).
PROFILE=$(readlink -f /root/.nix-profile)
R=${R:-/out/raw}
mkdir -p "$R/meta"
: >"$R/meta/docs_before.tsv"
for s in /usr/share/man/man*; do
  [ -d "$s" ] && printf '%s\t%s\n' "${s##*/}" "$(ls "$s" 2>/dev/null | wc -l)" >>"$R/meta/docs_before.tsv"
done
find /usr/share/man -type f 2>/dev/null | wc -l >"$R/meta/docs_before_total.txt"
cat >"$R/meta/dev_frame.txt" <<'EOF'
family=nixos
image=nixos/nix:latest
frame=development
matched_with=nixpkgs.gcc nixpkgs.gnumake nixpkgs.cmake nixpkgs.pkg-config nixpkgs.python3 nixpkgs.gdb
docs_packages=man-pages man-pages-posix texinfo-interactive bash-completion zsh fish
notes=nixos/nix:latest + ONE nix-env -iA call: the baseline NixOS frame (environment.corePackages+defaultPackages+network corePackages) + gcc gnumake cmake pkg-config python3 gdb + man-pages man-pages-posix texinfoInteractive bash-completion zsh fish. Two attr pairs cannot go into the same profile with the image's own set and are left out: nixpkgs.git (the image profile already carries git-minimal 2.56.1; nixpkgs.git collides on share/bash-completion/completions/git-prompt.sh) and nixpkgs.binutils (gcc-wrapper's binutils-wrapper and a separate binutils-wrapper both ship bin/gprof). The profile's buildEnv share farm is materialised into /usr/share (no FHS in the image).
EOF
NIXPKGS=$(readlink -f /nix/var/nix/profiles/per-user/root/channels/nixpkgs)
nix-env -q >"$R/meta/nix-profile-initial.txt" 2>&1 || true
{
  echo "profile=$PROFILE"
  echo "nixpkgs=$NIXPKGS"
  echo "channel_version=$(cat "$NIXPKGS/.version" 2>/dev/null)"
  echo "channel_revision=$(cat "$NIXPKGS/.git-revision" 2>/dev/null)"
  echo "os_release=absent (nixos/nix image ships no /etc/os-release)"
  echo "nix_version=$(nix --version 2>&1 | head -1)"
  echo "nix_uname=$(uname -a)"
} >"$R/meta/nix-channel.txt" 2>&1
DIRS_SAVE=$DIRS
DIRS="/root/.nix-profile/bin"
census "$R/programs_before_profile.tsv"
DIRS="$DIRS_SAVE /root/.nix-profile/bin /run/current-system/sw/bin"

echo "-- nixos dev frame + doc install (one call)"
nix-env -iA \
  nixpkgs.acl nixpkgs.attr nixpkgs.bashInteractive nixpkgs.bzip2 nixpkgs.coreutils-full \
  nixpkgs.cpio nixpkgs.curl nixpkgs.diffutils nixpkgs.findutils nixpkgs.gawk nixpkgs.getent \
  nixpkgs.getconf nixpkgs.gnugrep nixpkgs.gnupatch nixpkgs.gnused nixpkgs.gnutar nixpkgs.gzip \
  nixpkgs.xz nixpkgs.less nixpkgs.libcap nixpkgs.ncurses nixpkgs.netcat nixpkgs.mkpasswd \
  nixpkgs.procps nixpkgs.su nixpkgs.time nixpkgs.util-linux nixpkgs.which nixpkgs.zstd \
  nixpkgs.perl nixpkgs.rsync nixpkgs.strace \
  nixpkgs.host nixpkgs.hostname nixpkgs.iproute2 nixpkgs.iputils nixpkgs.nettools \
  nixpkgs.gcc nixpkgs.gnumake nixpkgs.cmake nixpkgs.pkg-config \
  nixpkgs.python3 nixpkgs.gdb \
  nixpkgs.man-pages nixpkgs.man-pages-posix nixpkgs.texinfoInteractive \
  nixpkgs.bash-completion nixpkgs.zsh nixpkgs.fish \
  >"$R/meta/nix-install.log" 2>&1 || echo "nix-env rc=$?"
nix-env -q >"$R/meta/nix-profile-packages.txt" 2>&1 || true
printf '%s\n' man-pages man-pages-posix texinfo-interactive bash-completion zsh fish \
  >"$R/meta/nix-doc-packages.txt"
printf '%s\n' acl attr bashInteractive bzip2 coreutils-full cpio curl diffutils findutils gawk \
  getent getconf gnugrep gnupatch gnused gnutar gzip xz less libcap ncurses netcat mkpasswd \
  procps su time util-linux which zstd perl rsync strace host hostname iproute2 iputils \
  nettools gcc gnumake binutils cmake git pkg-config python3 gdb \
  >"$R/meta/nix-frame-attrs.txt"
printf '%s\n' man-pages man-pages-posix texinfoInteractive bash-completion zsh fish \
  >"$R/meta/nix-doc-attrs.txt"
PROFILE=$(readlink -f /root/.nix-profile)
ls /nix/store >"$R/meta/nix-store-paths.txt" 2>&1 || true
{
  echo "## nix-env -q (default profile manifest, old-style)"
  nix-env -q 2>&1
  echo "## nix-env -q --out-path"
  nix-env -q --out-path 2>&1
  echo "## nix profile list (expected to fail: old-style manifest)"
  nix profile list 2>&1
} >"$R/meta/nix-profile.txt" 2>&1 || true

# content hashes (the host-side organize step cannot read /nix/store paths)
: >"$R/meta/nix-sha256.tsv"
for f in /root/.nix-profile/bin/* /bin/*; do
  [ -x "$f" ] || continue
  r=$(readlink -f "$f")
  [ -f "$r" ] || continue
  printf '%s\t%s\t%s\n' "$r" "$(wc -c <"$r" | tr -d ' ')" "$(sha256sum "$r" | cut -d' ' -f1)"
done 2>/dev/null | sort -u >>"$R/meta/nix-sha256.tsv"

# materialize the profile's buildEnv share farm into /usr/share (the FHS path the harness reads)
rm -f /usr/share 2>/dev/null || true
mkdir -p /usr/share
for sub in man info doc bash-completion zsh fish; do
  if [ -d "$PROFILE/share/$sub" ]; then
    cp -rL "$PROFILE/share/$sub" "/usr/share/$sub" 2>>"$R/meta/nix-materialize.log" \
      || echo "materialize failed: $sub"
  fi
done
mkdir -p /var/cache/man
MANPATH=/usr/share/man mandb -c >"$R/meta/mandb.log" 2>&1 || echo "mandb rc=$?"

PROFILE_STORE=$(readlink -f "$PROFILE")
find /nix/store -type f -path '*/share/man/*' 2>/dev/null | wc -l >"$R/meta/nix-store-man-files.txt" || true
find /nix/store -maxdepth 3 -type f -path '*/bin/*' 2>/dev/null | wc -l >"$R/meta/nix-store-bin-files.txt" || true
echo "$PROFILE_STORE" >"$R/meta/nix-profile-realpath.txt"
