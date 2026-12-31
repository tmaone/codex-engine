#!/bin/sh
# install.sh — install the codex binary from a GitHub Release (T173; ORD-169).
#
#   sh install.sh [VERSION]        VERSION defaults to "latest" (e.g. v0.1.0)
#
# Detects the platform (macOS/Linux × arm64/x86_64), downloads
# `codex-<version>-<target>.tar.gz` and its `.sha256`, verifies the digest, and installs the
# binary to `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`. Nothing else is touched; no sudo.
# Set CODEX_RELEASE_REPO to override the source repository (default tmaone/codex-engine).
set -eu

REPO=${CODEX_RELEASE_REPO:-tmaone/codex-engine}
VERSION=${1:-latest}
INSTALL_DIR=${CODEX_INSTALL_DIR:-$HOME/.local/bin}

os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m)
case "$os" in
  darwin) os_part=apple-darwin ;;
  linux) os_part=unknown-linux-gnu ;;
  *) echo "install.sh: unsupported OS $os" >&2; exit 1 ;;
esac
case "$arch" in
  arm64|aarch64) arch_part=aarch64 ;;
  x86_64|amd64) arch_part=x86_64 ;;
  *) echo "install.sh: unsupported architecture $arch" >&2; exit 1 ;;
esac
target="${arch_part}-${os_part}"

if [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
  tag=$(basename "$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")")
else
  tag=$VERSION
  base="https://github.com/${REPO}/releases/download/${tag}"
fi
name="codex-${tag}-${target}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
echo "== downloading ${name}.tar.gz (${tag}, ${target})"
curl -fsSL -o "$tmp/${name}.tar.gz" "${base}/${name}.tar.gz"
curl -fsSL -o "$tmp/${name}.tar.gz.sha256" "${base}/${name}.tar.gz.sha256"
echo "== verifying sha256"
(cd "$tmp" && if command -v shasum >/dev/null 2>&1; then shasum -a 256 -c "${name}.tar.gz.sha256"; else sha256sum -c "${name}.tar.gz.sha256"; fi)
tar -C "$tmp" -xzf "$tmp/${name}.tar.gz"
mkdir -p "$INSTALL_DIR"
install -m 755 "$tmp/${name}/codex" "$INSTALL_DIR/codex" 2>/dev/null || {
  cp "$tmp/${name}/codex" "$INSTALL_DIR/codex"
  chmod 755 "$INSTALL_DIR/codex"
}
echo "== installed $("$INSTALL_DIR/codex" --version) at $INSTALL_DIR/codex"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "note: add $INSTALL_DIR to your PATH" ;;
esac
