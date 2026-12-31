#!/bin/sh
# install.sh — install the codex binary (and, on Linux, the systemd user unit) from a GitHub
# Release (T173; ORD-169; ORD-185).
#
#   sh install.sh [VERSION]          VERSION defaults to "latest" (e.g. v0.1.0-rc.1)
#
# Platform legs: macOS arm64 / x86_64 and Linux x86_64 / aarch64. The script downloads
# `codex-<tag>-<target>.tar.gz` and its `.sha256`, verifies the digest, and installs the binary to
# `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`. On Linux it also places the systemd **user** unit
# (`codex-daemon.service`, the name from ORD-172) into
# `${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/` and prints the `systemctl --user` line; the
# unit comes from the release tarball when it carries one, else from `packaging/linux/` at the
# same tag. Nothing needs sudo; only the install dir, the unit file and a temp dir are touched.
#
# Environment:
#   CODEX_RELEASE_REPO   source repository (default tmaone/codex-engine)
#   CODEX_RELEASE_BASE   base URL that holds the tarball and `.sha256` (default the GitHub release
#                        URL; accepts a `file://` directory for offline/mirror/local installs)
#   CODEX_SOURCE_BASE    base URL holding `packaging/linux/codex-daemon.service` at the tag
#                        (default the repository's raw URL at that tag)
#   CODEX_INSTALL_DIR    where the binary goes (default `$HOME/.local/bin`)
#   CODEX_TARGET         force a `<arch>-<os>` target (default: detected from `uname`)
#   CODEX_NO_UNIT        set to 1 to skip the Linux unit placement
set -eu

REPO=${CODEX_RELEASE_REPO:-tmaone/codex-engine}
VERSION=${1:-latest}
INSTALL_DIR=${CODEX_INSTALL_DIR:-$HOME/.local/bin}

if [ -n "${CODEX_TARGET:-}" ]; then
  target=$CODEX_TARGET
else
  os=$(uname -s | tr '[:upper:]' '[:lower:]')
  arch=$(uname -m)
  case "$os" in
    darwin) os_part=apple-darwin ;;
    linux) os_part=unknown-linux-gnu ;;
    *) echo "install.sh: unsupported OS $os (macOS and Linux only)" >&2; exit 1 ;;
  esac
  case "$arch" in
    arm64|aarch64) arch_part=aarch64 ;;
    x86_64|amd64) arch_part=x86_64 ;;
    *) echo "install.sh: unsupported architecture $arch (arm64 and x86_64 only)" >&2; exit 1 ;;
  esac
  target="${arch_part}-${os_part}"
fi
case "$target" in
  *linux*) platform=linux ;;
  *darwin*) platform=macos ;;
  *) echo "install.sh: unsupported target $target" >&2; exit 1 ;;
esac

if [ "$VERSION" = "latest" ]; then
  tag=$(basename "$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")")
  base=${CODEX_RELEASE_BASE:-https://github.com/${REPO}/releases/latest/download}
else
  tag=$VERSION
  base=${CODEX_RELEASE_BASE:-https://github.com/${REPO}/releases/download/${tag}}
fi
base=${base%/}
source_base=${CODEX_SOURCE_BASE:-https://raw.githubusercontent.com/${REPO}/${tag}/packaging/linux}
source_base=${source_base%/}
name="codex-${tag}-${target}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "== downloading ${name}.tar.gz (${tag}, ${target})"
curl -fsSL -o "$tmp/${name}.tar.gz" "${base}/${name}.tar.gz" || {
  echo "install.sh: no ${name}.tar.gz at ${base} — check the tag and the platform" >&2
  exit 1
}
curl -fsSL -o "$tmp/${name}.tar.gz.sha256" "${base}/${name}.tar.gz.sha256" || {
  echo "install.sh: no ${name}.tar.gz.sha256 at ${base} — refusing to install an unverified binary" >&2
  exit 1
}
echo "== verifying sha256"
# the release writes `<digest>  <file>`; a mirror may carry the digest alone — take the first field
want=$(awk '{print $1}' "$tmp/${name}.tar.gz.sha256" | head -1)
if command -v sha256sum >/dev/null 2>&1; then
  got=$(sha256sum "$tmp/${name}.tar.gz" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
  got=$(shasum -a 256 "$tmp/${name}.tar.gz" | awk '{print $1}')
else
  echo "install.sh: neither sha256sum nor shasum is available; refusing to install unverified" >&2
  exit 1
fi
if [ "$want" != "$got" ]; then
  echo "install.sh: sha256 mismatch for ${name}.tar.gz (expected ${want}, got ${got})" >&2
  exit 1
fi
echo "== sha256 ok (${got})"

tar -C "$tmp" -xzf "$tmp/${name}.tar.gz"
bin_src="$tmp/${name}/codex"
[ -f "$bin_src" ] || bin_src="$tmp/codex"
if [ ! -f "$bin_src" ]; then
  echo "install.sh: the tarball has no codex binary (expected ${name}/codex)" >&2
  exit 1
fi

mkdir -p "$INSTALL_DIR"
if ! install -m 755 "$bin_src" "$INSTALL_DIR/codex" 2>/dev/null; then
  cp "$bin_src" "$INSTALL_DIR/codex"
  chmod 755 "$INSTALL_DIR/codex"
fi
echo "== installed $("$INSTALL_DIR/codex" --version) at $INSTALL_DIR/codex"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "note: add ${INSTALL_DIR} to your PATH" ;;
esac

if [ "$platform" = "linux" ] && [ "${CODEX_NO_UNIT:-0}" != "1" ]; then
  unit_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
  mkdir -p "$unit_dir"
  unit="$unit_dir/codex-daemon.service"
  placed=0
  if [ -f "$tmp/${name}/codex-daemon.service" ]; then
    cp "$tmp/${name}/codex-daemon.service" "$unit"
    placed=1
  elif [ -f "$tmp/codex-daemon.service" ]; then
    cp "$tmp/codex-daemon.service" "$unit"
    placed=1
  elif curl -fsSL -o "$tmp/codex-daemon.service" "${source_base}/codex-daemon.service" 2>/dev/null; then
    cp "$tmp/codex-daemon.service" "$unit"
    placed=1
  fi
  if [ "$placed" = "1" ]; then
    echo "== installed the systemd user unit at $unit"
    echo "   enable it with: systemctl --user daemon-reload && systemctl --user enable --now codex-daemon.service"
    case "$INSTALL_DIR" in
      "$HOME/.local/bin") ;;
      *) echo "   note: the unit's ExecStart is %h/.local/bin/codex — edit it for ${INSTALL_DIR}/codex" ;;
    esac
  else
    echo "note: no systemd unit was found for ${tag}; render one with \`codex daemon unit --print --manager systemd\`"
  fi
fi
