#!/usr/bin/env bash
# T141 macOS live service check (ORD-141): real launchd agent `dev.codex.engine.agent`
# install -> healthy status -> socket status -> stop (parked) -> start -> uninstall -> gone.
# Temp CODEX_STATE_DIR/CODEX_SOCKET only; cleanup trap leaves no agent, plist or temp dir behind.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
BIN="$ROOT/target/release/codex"
LABEL="dev.codex.engine.agent"
UID_NUM="$(id -u)"
UNIT="$HOME/Library/LaunchAgents/$LABEL.plist"

if [[ ! -x "$BIN" ]] || find crates/codex-cli/src crates/codex-proto/src \
    crates/codex-cli/Cargo.toml crates/codex-proto/Cargo.toml -newer "$BIN" -print -quit 2>/dev/null | grep -q .; then
    echo "== build release =="
    cargo build --release -p codex-cli
fi

TMP="$(mktemp -d /tmp/codex-m7.XXXXXX)"
STATE="$TMP/state"
SOCKET="$TMP/daemon.sock"
export CODEX_STATE_DIR="$STATE"
export CODEX_SOCKET="$SOCKET"
export CODEX_SERVICE_LIVE=1

cleanup() {
    local status=$?
    set +e
    "$BIN" service uninstall --manager launchd >/dev/null 2>&1
    launchctl bootout "gui/$UID_NUM/$LABEL" >/dev/null 2>&1
    [[ -f "$UNIT" ]] && /usr/bin/trash "$UNIT" >/dev/null 2>&1
    [[ -d "$TMP" ]] && /usr/bin/trash "$TMP" >/dev/null 2>&1
    exit "$status"
}
trap cleanup EXIT INT TERM

echo "== host =="
echo "macOS $(sw_vers -productVersion) $(uname -m)"
echo "rustc $(rustc --version)"
echo "binary $BIN"
if git rev-parse --short HEAD >/dev/null 2>&1; then
    echo "git $(git rev-parse --short HEAD)"
fi

if [[ -f "$UNIT" ]] || launchctl print "gui/$UID_NUM/$LABEL" >/dev/null 2>&1; then
    echo "== cleanup previous run =="
    "$BIN" service uninstall --manager launchd || true
    [[ -f "$UNIT" ]] && /usr/bin/trash "$UNIT" >/dev/null 2>&1
    launchctl bootout "gui/$UID_NUM/$LABEL" >/dev/null 2>&1 || true
fi

echo "== install =="
"$BIN" service install --manager launchd

status_json=""
for _ in $(seq 1 120); do
    status_json="$("$BIN" service status --manager launchd --json 2>/dev/null || true)"
    if [[ -n "$status_json" ]] && jq -e \
        '.loaded == true and .running == true and (.pid | type == "number") and (.version | type == "string") and ((.version | length) > 0)' \
        <<<"$status_json" >/dev/null 2>&1; then
        break
    fi
    sleep 0.1
done
if [[ -z "$status_json" ]] || ! jq -e \
    '.loaded == true and .running == true and (.pid | type == "number") and (.version | type == "string") and ((.version | length) > 0)' \
    <<<"$status_json" >/dev/null 2>&1; then
    echo "FAIL: service status not healthy: $status_json" >&2
    exit 1
fi
echo "== status (installed/running) =="
echo "$status_json"

echo "== socket status =="
socket_reply="$(printf '%s\n' '{"op":"status"}' | nc -U "$SOCKET" -w 2 || true)"
echo "$socket_reply"
if ! jq -e '.running == true and (.pid | type == "number") and (.socket | type == "string")' \
    <<<"$socket_reply" >/dev/null 2>&1; then
    echo "FAIL: socket status is not healthy: $socket_reply" >&2
    exit 1
fi

echo "== stop =="
"$BIN" service stop --manager launchd
parked=""
for _ in $(seq 1 120); do
    parked="$("$BIN" service status --manager launchd --json 2>/dev/null || true)"
    if [[ -n "$parked" ]] && jq -e '.loaded == true and .running == false' <<<"$parked" >/dev/null 2>&1; then
        break
    fi
    sleep 0.1
done
if [[ -z "$parked" ]] || ! jq -e '.loaded == true and .running == false' <<<"$parked" >/dev/null 2>&1; then
    echo "FAIL: service did not park: $parked" >&2
    exit 1
fi
echo "$parked"

echo "== start =="
"$BIN" service start --manager launchd
running=""
for _ in $(seq 1 120); do
    running="$("$BIN" service status --manager launchd --json 2>/dev/null || true)"
    if [[ -n "$running" ]] && jq -e \
        '.loaded == true and .running == true and (.pid | type == "number") and (.version | type == "string") and ((.version | length) > 0)' \
        <<<"$running" >/dev/null 2>&1; then
        break
    fi
    sleep 0.1
done
if [[ -z "$running" ]] || ! jq -e \
    '.loaded == true and .running == true and (.pid | type == "number") and (.version | type == "string") and ((.version | length) > 0)' \
    <<<"$running" >/dev/null 2>&1; then
    echo "FAIL: service did not restart: $running" >&2
    exit 1
fi
echo "$running"

echo "== uninstall =="
"$BIN" service uninstall --manager launchd
if [[ -e "$UNIT" ]]; then
    echo "FAIL: plist still exists at $UNIT" >&2
    exit 1
fi
if launchctl print "gui/$UID_NUM/$LABEL" >/dev/null 2>&1; then
    echo "FAIL: launchctl still knows $LABEL" >&2
    exit 1
fi
echo "plist gone: $UNIT"
echo "launchctl print gui/$UID_NUM/$LABEL: failed as expected"
echo "PASS: macOS launchd live check"
