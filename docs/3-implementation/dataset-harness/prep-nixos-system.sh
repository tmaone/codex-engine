# prep-nixos-system.sh — sourced by in_container.sh (POSIX sh), AFTER the "before" census.
# FULL environment.systemPackages-sized NixOS profile (supersedes prep-nixos.sh = nixos-minimal):
#   frame (environment.corePackages + defaultPackages + network-interfaces corePackages)
#   + systemd suite + nixos-* tools + installer/base profile (profiles/base.nix) tools
#   + filesystem tools + base system tools (shadow/sudo/dbus/kmod/logrotate/file/psmisc/...).
# All attrs are installed in ONE nix-env -iA call (a second call fails, see R-PROG-DATASET-nixos.md).
#
# ROUTE (protocol §5, option a): nixos/nix:latest + a NixOS "base system" profile built with
# `nix-env -iA` from the nixpkgs channel that ships in the image. No nixos-rebuild, no
# nixos-generate, no VM: the image is NOT a NixOS system (it is dockerTools.buildLayeredImage of
# NixOS/nix docker.nix): no /run/current-system, no /etc/os-release, no /usr/bin, no systemd.
# Everything is a symlink into /nix/store; the default profile env
# (/nix/var/nix/profiles/default -> ...-user-environment) is the buildEnv symlink farm that
# plays the role of /run/current-system/sw on a real NixOS system.
#
# FRAME ("normal, not slimmed" NixOS): NixOS's own definition of a normal interactive system —
#   environment.corePackages + environment.defaultPackages, declared in
#   nixos/modules/config/system-path.nix = acl attr bashInteractive bzip2 coreutils-full cpio curl
#   diffutils findutils gawk getent getconf gnugrep gnupatch gnused gnutar gzip xz less libcap
#   ncurses netcat mkpasswd procps su time util-linux which zstd + perl rsync strace.
#   Plus the extra corePackages that nixos/modules/tasks/network-interfaces.nix adds to EVERY
#   NixOS system: host hostname iproute2 iputils (ping) nettools (ifconfig, hostname, host).
# DOC PACKAGES (marked added_for_docs by organize-nixos.py, by owning package):
#   man-pages, texinfoInteractive (the NixOS-documented way to get the `info` reader),
#   bash-completion, zsh, fish (completion carriers). man-db/groff/man are already in the image.
#   Frame + doc packages are installed in ONE `nix-env -iA` call: adding doc packages to a profile
#   that nix-env has already rewritten once fails in this nix/nixpkgs pair with
#   "error: this derivation has bad 'meta.outputsToInstall'" (reproduced; see the report).
#   added_for_docs is therefore decided by package ownership (store path), not by a census diff.
#
# NixOS particulars handled here:
#  * the harness's "before" census cannot see the profile tree (DIRS has /run/current-system/sw/bin,
#    which does not exist in this image), so we census the image's own default profile BEFORE
#    installing anything -> programs_before_profile.tsv (baseline, not added_for_docs).
#  * man/info/doc/completion trees are a buildEnv symlink farm under $PROFILE/share/*, not
#    /usr/share/*; the harness tars /usr/share/*, so the farm is dereferenced into /usr/share/*
#    (the image's /usr/share is a dangling symlink -> /nix/var/nix/profiles/share; replaced by a
#    real directory). This mirrors what /run/current-system/sw/share/* is on a real NixOS system.
#  * gawk is missing from the image and in_container.sh needs awk -> installed in the frame step,
#    before the after-census/awk use.

PROFILE=$(readlink -f /root/.nix-profile)
R=${R:-/out/raw}
mkdir -p "$R/meta"

# ---- 0. image state + census of the image's own default profile tree (the real "before") ----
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
# from here on the profile bin dir is part of the census surface
DIRS="$DIRS_SAVE /root/.nix-profile/bin /run/current-system/sw/bin"

# ---- 1. frame + doc packages in one nix-env -iA call ----
echo "-- nixos frame + doc install"
nix-env -iA \
  nixpkgs.acl nixpkgs.attr nixpkgs.bashInteractive nixpkgs.bzip2 nixpkgs.coreutils-full \
  nixpkgs.cpio nixpkgs.curl nixpkgs.diffutils nixpkgs.findutils nixpkgs.gawk nixpkgs.getent \
  nixpkgs.getconf nixpkgs.gnugrep nixpkgs.gnupatch nixpkgs.gnused nixpkgs.gnutar nixpkgs.gzip \
  nixpkgs.xz nixpkgs.less nixpkgs.libcap nixpkgs.ncurses nixpkgs.netcat nixpkgs.mkpasswd \
  nixpkgs.procps nixpkgs.su nixpkgs.time nixpkgs.util-linux nixpkgs.which nixpkgs.zstd \
  nixpkgs.perl nixpkgs.rsync nixpkgs.strace \
  nixpkgs.host nixpkgs.hostname nixpkgs.iproute2 nixpkgs.iputils nixpkgs.nettools \
  nixpkgs.systemd \
  nixpkgs.nixos-rebuild nixpkgs.nixos-install nixpkgs.nixos-enter nixpkgs.nixos-option \
  nixpkgs.nixos-build-vms \
  nixpkgs.w3m-nographics nixpkgs.testdisk nixpkgs.ms-sys nixpkgs.efibootmgr nixpkgs.efivar \
  nixpkgs.parted nixpkgs.gptfdisk nixpkgs.ddrescue nixpkgs.ccrypt nixpkgs.cryptsetup \
  nixpkgs.vim nixpkgs.fuse3 nixpkgs.sshfs-fuse nixpkgs.socat nixpkgs.screen nixpkgs.tcpdump \
  nixpkgs.sdparm nixpkgs.hdparm nixpkgs.smartmontools nixpkgs.pciutils nixpkgs.usbutils \
  nixpkgs.nvme-cli nixpkgs.unzip nixpkgs.zip nixpkgs.jq \
  nixpkgs.e2fsprogs nixpkgs.dosfstools nixpkgs.xfsprogs nixpkgs.btrfs-progs nixpkgs.f2fs-tools \
  nixpkgs.ntfs3g nixpkgs.cifs-utils \
  nixpkgs.shadow nixpkgs.sudo nixpkgs.dbus nixpkgs.kmod nixpkgs.logrotate nixpkgs.file \
  nixpkgs.psmisc nixpkgs.cronie nixpkgs.gnupg \
  nixpkgs.man-pages nixpkgs.texinfoInteractive nixpkgs.bash-completion nixpkgs.zsh \
  nixpkgs.fish \
  >"$R/meta/nix-install.log" 2>&1 || echo "nix-env rc=$?"
nix-env -q >"$R/meta/nix-profile-packages.txt" 2>&1 || true
printf '%s\n' man-pages texinfo-interactive bash-completion zsh fish \
  >"$R/meta/nix-doc-packages.txt"
# frame attrs (nixos-minimal) kept in nix-frame-attrs.txt; the full systemPackages-sized
# additions are recorded separately in nix-system-attrs.txt (organize-nixos.py reads both)
printf '%s\n' acl attr bashInteractive bzip2 coreutils-full cpio curl diffutils findutils gawk \
  getent getconf gnugrep gnupatch gnused gnutar gzip xz less libcap ncurses netcat mkpasswd \
  procps su time util-linux which zstd perl rsync strace host hostname iproute2 iputils \
  nettools >"$R/meta/nix-frame-attrs.txt"
printf '%s\n' systemd nixos-rebuild nixos-install nixos-enter nixos-option nixos-build-vms \
  w3m-nographics testdisk ms-sys efibootmgr efivar parted gptfdisk ddrescue ccrypt cryptsetup \
  vim fuse3 sshfs-fuse socat screen tcpdump sdparm hdparm smartmontools pciutils usbutils \
  nvme-cli unzip zip jq \
  e2fsprogs dosfstools xfsprogs btrfs-progs f2fs-tools ntfs3g cifs-utils \
  shadow sudo dbus kmod logrotate file psmisc cronie gnupg \
  >"$R/meta/nix-system-attrs.txt"
printf '%s\n' man-pages texinfoInteractive bash-completion zsh fish \
  >"$R/meta/nix-doc-attrs.txt"
# the install REPLACES the profile env: re-resolve the profile symlink (the old env store path
# still exists and would give a stale bin/ and share/ tree)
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

# ---- 2b. content hashes (the host-side organize step cannot read /nix/store paths) ----
: >"$R/meta/nix-sha256.tsv"
for f in /root/.nix-profile/bin/* /bin/*; do
  [ -x "$f" ] || continue
  r=$(readlink -f "$f")
  [ -f "$r" ] || continue
  printf '%s\t%s\t%s\n' "$r" "$(wc -c <"$r" | tr -d ' ')" "$(sha256sum "$r" | cut -d' ' -f1)"
done 2>/dev/null | sort -u >>"$R/meta/nix-sha256.tsv"

# ---- 3. materialize the profile's buildEnv share farm into /usr/share (FHS path the harness reads) ----
rm -f /usr/share 2>/dev/null || true     # dangling symlink in the image
mkdir -p /usr/share
for sub in man info doc bash-completion zsh fish; do
  if [ -d "$PROFILE/share/$sub" ]; then
    cp -rL "$PROFILE/share/$sub" "/usr/share/$sub" 2>>"$R/meta/nix-materialize.log" \
      || echo "materialize failed: $sub"
  fi
done
mkdir -p /var/cache/man
MANPATH=/usr/share/man mandb -c >"$R/meta/mandb.log" 2>&1 || echo "mandb rc=$?"

# ---- 4. store-wide inventory (record only: man pages of store paths not in the profile) ----
PROFILE_STORE=$(readlink -f "$PROFILE")
find /nix/store -type f -path '*/share/man/*' 2>/dev/null | wc -l >"$R/meta/nix-store-man-files.txt" || true
find /nix/store -maxdepth 3 -type f -path '*/bin/*' 2>/dev/null | wc -l >"$R/meta/nix-store-bin-files.txt" || true
echo "$PROFILE_STORE" >"$R/meta/nix-profile-realpath.txt"

# ---- 5. done: DIRS already contains /root/.nix-profile/bin for the after-census ----
# /run/current-system/sw/bin does not exist in this image (kept in DIRS for uniformity with a
# real NixOS system, harmless if absent).