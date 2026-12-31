#!/bin/sh
# audit_formula.sh — the checks the Homebrew formula and the Linux unit can pass on a host with no
# published release yet (no network, no tap).
#
#   sh packaging/tests/audit_formula.sh [<codex-binary>]
#
# Runs: `ruby -c` on the formula, `brew style` when brew is present, the structural checks
# `brew audit --strict` would make without fetching an asset (version agrees with Cargo.toml, both
# mac targets have a url and a sha256, the `test do` block runs `codex --version`), a
# `pin-sha256.sh` round trip on a copy of the formula, and the `test do` assertion simulated
# against the locally built binary.
set -eu

ROOT=$(cd -- "$(dirname -- "$0")/../.." && pwd)
FORMULA="$ROOT/packaging/homebrew/codex.rb"
UNIT="$ROOT/packaging/linux/codex-daemon.service"
BIN=${1:-$ROOT/target/release/codex}
[ -x "$BIN" ] || BIN=$ROOT/target/debug/codex
fail() { echo "FAIL: $*" >&2; exit 1; }

# 1. Ruby syntax
ruby -c "$FORMULA" >/dev/null || fail "ruby -c rejected the formula"
echo "ok  1: ruby -c packaging/homebrew/codex.rb"

# 2. the version the formula pins is the workspace version
cargo_version=$(grep -m1 '^version = "' "$ROOT/Cargo.toml" | cut -d'"' -f2)
formula_version=$(sed -n 's/^ *version "\(.*\)"$/\1/p' "$FORMULA" | head -1)
[ "$cargo_version" = "$formula_version" ] \
  || fail "formula version ${formula_version} != Cargo.toml ${cargo_version}"
echo "ok  2: formula version ${formula_version} matches Cargo.toml"

# 3. structure `brew audit` checks offline
grep -q 'url "https://github.com/tmaone/codex-engine/releases/download/v#{version}/codex-v#{version}-aarch64-apple-darwin.tar.gz"' "$FORMULA" \
  || fail "no arm64 release url"
grep -q 'url "https://github.com/tmaone/codex-engine/releases/download/v#{version}/codex-v#{version}-x86_64-apple-darwin.tar.gz"' "$FORMULA" \
  || fail "no intel release url"
[ "$(grep -c 'sha256 "' "$FORMULA")" -eq 2 ] || fail "expected two sha256 lines (arm, intel)"
grep -q '^  test do$' "$FORMULA" || fail "no test do block"
awk '/^  test do$/,/^  end$/' "$FORMULA" | grep -q -- '--version' || fail "test do does not run codex --version"
grep -q 'license any_of: \["MIT", "Apache-2.0"\]' "$FORMULA" || fail "licence is not the SPDX any_of pair"
grep -qE '^  desc ".+"$' "$FORMULA" || fail "no desc"
grep -q '^  homepage "https://github.com/tmaone/codex-engine"$' "$FORMULA" || fail "no homepage"
echo "ok  3: formula structure (two urls, two sha256, desc, homepage, licence, test do)"

# 4. brew style (rubocop inside brew) when brew is installed
if command -v brew >/dev/null 2>&1; then
  if brew style "$FORMULA" >"${TMPDIR:-/tmp}/formula-style.log" 2>&1; then
    echo "ok  4: brew style packaging/homebrew/codex.rb"
  else
    echo "FAIL: brew style:"
    sed -n '1,40p' "${TMPDIR:-/tmp}/formula-style.log" >&2
    exit 1
  fi
else
  echo "skip 4: brew is not installed"
fi

# 5. pin-sha256.sh round trip on a copy (the pinned formula here keeps its placeholders)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/dist"
cp "$FORMULA" "$work/codex.rb"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  : > "$work/dist/codex-v0.1.0-rc.1-${target}.tar.gz"
  printf '%s  %s\n' \
    "$(printf '%s' "$target" | { if command -v sha256sum >/dev/null 2>&1; then sha256sum; else shasum -a 256; fi; } | awk '{print $1}')" \
    "codex-v0.1.0-rc.1-${target}.tar.gz" > "$work/dist/codex-v0.1.0-rc.1-${target}.tar.gz.sha256"
done
sh "$ROOT/packaging/homebrew/pin-sha256.sh" "$work/dist" "$work/codex.rb" >/dev/null || fail "pin-sha256.sh failed"
grep -q 'sha256 "0000000000000000000000000000000000000000000000000000000000000000"' "$work/codex.rb" \
  && fail "pin-sha256.sh left the placeholders"
ruby -c "$work/codex.rb" >/dev/null || fail "pinned formula is not valid Ruby"
[ "$(grep -cE '^ *sha256 "[0-9a-f]{64}"' "$work/codex.rb")" -eq 2 ] || fail "pinned formula has no 64-hex digests"
echo "ok  5: pin-sha256.sh pins both digests and keeps the formula valid Ruby"

# 6. the `test do` assertion, simulated against the locally built binary
if [ -x "$BIN" ]; then
  reported=$("$BIN" --version | awk '{print $NF}')
  [ "$reported" = "$formula_version" ] || fail "binary reports ${reported}, formula pins ${formula_version}"
  echo "ok  6: test do simulation: $("$BIN" --version) matches the pinned version"
else
  echo "skip 6: no codex binary built ($BIN) — run cargo build -p codex-cli first"
fi

# 7. the Linux unit: structure and no CRLF
grep -q '^\[Unit\]$' "$UNIT" || fail "unit has no [Unit]"
grep -q '^\[Service\]$' "$UNIT" || fail "unit has no [Service]"
grep -q '^\[Install\]$' "$UNIT" || fail "unit has no [Install]"
grep -q '^ExecStart=%h/.local/bin/codex daemon run$' "$UNIT" || fail "unit ExecStart"
grep -q '^WantedBy=default.target$' "$UNIT" || fail "unit WantedBy"
if od -c "$UNIT" | grep -q '\\r'; then fail "unit has CRLF line endings"; fi
if command -v systemd-analyze >/dev/null 2>&1; then
  systemd-analyze verify "$UNIT" || fail "systemd-analyze verify rejected the unit"
  echo "ok  7: systemd-analyze verify packaging/linux/codex-daemon.service"
else
  echo "ok  7: unit structure checked (systemd-analyze is not available on this host)"
fi
echo "all formula and unit checks passed"
