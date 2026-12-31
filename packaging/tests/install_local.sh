#!/bin/sh
# install_local.sh — exercise `install.sh` end to end from local tarballs, no network.
#
#   sh packaging/tests/install_local.sh [<codex-binary>]
#
# Stages a release-shaped `dist/` for the tag `v0.1.0-rc.1` (the tarball layout the release
# workflow produces: `codex-<tag>-<target>/{codex,README.md,LICENSE-*}`, plus
# `.tar.gz.sha256`), then runs `install.sh` against it for:
#   1. the host's own target (macOS on this host),
#   2. the Linux x86_64 leg — the script's platform branch is driven by a fake `uname` on PATH,
#      so the target, the unit fetch and the `systemctl --user` line are all exercised,
#   3. the unit-from-tarball path (when the tarball carries `codex-daemon.service`),
#   4. a tampered digest, which must fail before anything is installed.
# `file://` release bases are used (`CODEX_RELEASE_BASE` / `CODEX_SOURCE_BASE`) and every install
# goes into a temp prefix. Exit 0 means every leg passed.
set -eu

ROOT=$(cd -- "$(dirname -- "$0")/../.." && pwd)
BIN=${1:-$ROOT/target/release/codex}
[ -x "$BIN" ] || BIN=$ROOT/target/debug/codex
[ -x "$BIN" ] || { echo "install_local: no codex binary at $BIN (build it first)" >&2; exit 1; }
INSTALL="$ROOT/install.sh"
VERSION=v0.1.0-rc.1
WANT="codex $(printf '%s' "$VERSION" | sed 's/^v//')"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
dist="$work/dist"
src="$work/src"
mkdir -p "$dist" "$src/packaging/linux" "$work/home"
cp "$ROOT/packaging/linux/codex-daemon.service" "$src/packaging/linux/"

digest() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{print $1}'
  else shasum -a 256 "$1" | awk '{print $1}'; fi
}

stage() {
  target=$1; extra=${2:-}
  dir="$work/stage/codex-${VERSION}-${target}"
  mkdir -p "$dir"
  cp "$BIN" "$dir/codex"
  chmod 755 "$dir/codex"
  cp "$ROOT/README.md" "$dir/README.md"
  cp "$ROOT/LICENSE-MIT" "$ROOT/LICENSE-APACHE" "$dir/"
  [ -n "$extra" ] && cp "$extra" "$dir/codex-daemon.service"
  tar -C "$work/stage" -czf "$dist/codex-${VERSION}-${target}.tar.gz" "codex-${VERSION}-${target}"
  (cd "$dist" && printf '%s  %s\n' "$(digest "$dist/codex-${VERSION}-${target}.tar.gz")" \
    "codex-${VERSION}-${target}.tar.gz" > "codex-${VERSION}-${target}.tar.gz.sha256")
}

fail() { echo "FAIL: $*" >&2; exit 1; }

# ---- leg 1: the host's own target ----
os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m)
case "$os" in darwin) op=apple-darwin ;; linux) op=unknown-linux-gnu ;; *) fail "unsupported host $os" ;; esac
case "$arch" in arm64|aarch64) ap=aarch64 ;; x86_64|amd64) ap=x86_64 ;; *) fail "unsupported arch $arch" ;; esac
host_target="${ap}-${op}"
stage "$host_target"
prefix="$work/prefix-host"
out=$(HOME="$work/home" CODEX_INSTALL_DIR="$prefix/bin" CODEX_RELEASE_BASE="file://$dist" \
  sh "$INSTALL" "$VERSION" 2>&1) || fail "host leg failed: $out"
[ "$("$prefix/bin/codex" --version)" = "$WANT" ] || fail "host leg version: $("$prefix/bin/codex" --version)"
printf '%s' "$out" | grep -q "sha256 ok" || fail "host leg did not verify the digest"
printf '%s' "$out" | grep -q "installed ${WANT}" || fail "host leg output: $out"
echo "ok  leg 1: host target $host_target installed at a temp prefix ($WANT)"

# ---- leg 2: Linux x86_64 via a fake uname ----
linux_target=x86_64-unknown-linux-gnu
stage "$linux_target"
mkdir -p "$work/fakes"
cat > "$work/fakes/uname" <<'EOF'
#!/bin/sh
case "$1" in -s) echo Linux ;; -m) echo x86_64 ;; *) echo Linux ;; esac
EOF
chmod 755 "$work/fakes/uname"
prefix2="$work/prefix-linux"
config2="$work/config-linux"
out=$(PATH="$work/fakes:$PATH" HOME="$work/home" XDG_CONFIG_HOME="$config2" \
  CODEX_INSTALL_DIR="$prefix2/bin" CODEX_RELEASE_BASE="file://$dist" \
  CODEX_SOURCE_BASE="file://$src/packaging/linux" \
  sh "$INSTALL" "$VERSION" 2>&1) || fail "linux leg failed: $out"
unit="$config2/systemd/user/codex-daemon.service"
[ -f "$unit" ] || fail "linux leg: no unit at $unit ($out)"
grep -q '^ExecStart=%h/.local/bin/codex daemon run$' "$unit" || fail "unit ExecStart: $(cat "$unit")"
grep -q '^WantedBy=default.target$' "$unit" || fail "unit WantedBy: $(cat "$unit")"
grep -q '^\[Install\]$' "$unit" || fail "unit has no [Install] section"
grep -q '^\[Service\]$' "$unit" || fail "unit has no [Service] section"
printf '%s' "$out" | grep -q "systemctl --user enable --now codex-daemon.service" \
  || fail "linux leg did not print the enable line: $out"
printf '%s' "$out" | grep -q "installed the systemd user unit at $unit" || fail "linux leg unit message: $out"
[ "$("$prefix2/bin/codex" --version)" = "$WANT" ] || fail "linux leg version"
echo "ok  leg 2: Linux x86_64 target, unit placed at the XDG config path, enable line printed"

# ---- leg 3: the unit arriving inside the tarball wins over the source-base fetch ----
stage "$linux_target" "$ROOT/packaging/linux/codex-daemon.service"
prefix3="$work/prefix-linux-unit"
config3="$work/config-linux-unit"
out=$(PATH="$work/fakes:$PATH" HOME="$work/home" XDG_CONFIG_HOME="$config3" \
  CODEX_INSTALL_DIR="$prefix3/bin" CODEX_RELEASE_BASE="file://$dist" \
  CODEX_SOURCE_BASE="file://$work/no-such-source" \
  sh "$INSTALL" "$VERSION" 2>&1) || fail "unit-from-tarball leg failed: $out"
[ -f "$config3/systemd/user/codex-daemon.service" ] || fail "leg 3: no unit placed"
echo "ok  leg 3: unit read from the tarball when the tarball carries it"

# ---- leg 4: a tampered digest stops the install ----
printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" \
  "codex-${VERSION}-${linux_target}.tar.gz" > "$dist/codex-${VERSION}-${linux_target}.tar.gz.sha256"
prefix4="$work/prefix-tampered"
if PATH="$work/fakes:$PATH" HOME="$work/home" XDG_CONFIG_HOME="$work/config-tampered" \
  CODEX_INSTALL_DIR="$prefix4/bin" CODEX_RELEASE_BASE="file://$dist" \
  sh "$INSTALL" "$VERSION" > "$work/tamper.log" 2>&1; then
  fail "leg 4: install.sh accepted a tampered digest"
fi
grep -q "sha256 mismatch" "$work/tamper.log" || fail "leg 4: no mismatch message: $(cat "$work/tamper.log")"
[ ! -e "$prefix4/bin/codex" ] || fail "leg 4: a binary was installed despite the bad digest"
echo "ok  leg 4: tampered digest refused, nothing installed"

echo "all install.sh legs passed"
