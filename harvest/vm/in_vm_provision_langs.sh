#!/bin/sh
# harvest/vm/in_vm_provision_langs.sh — the language layer of the development landscape (2-R94/B6).
# Runs INSIDE the VM as root:
#   sudo env OUT=/var/tmp/codex-langprov HARVEST_DIR=/tmp/codex-harvest OWNER=dpkg sh in_vm_provision_langs.sh
#
# Installs the language toolchains + package-manager families of spec §12.4 from
# harvest/vm/devlangs.json (required batch, then optional batch, each best-effort and logged),
# then writes meta/dev_langs.tsv: language<TAB>tool<TAB>path<TAB>version<TAB>present|absent
# plus meta/lang_commands.tsv, meta/lang_rc.tsv, langprov.log, meta/langprov_finished.
# Idempotent: meta/langprov_finished skips (FORCE_LANG=1 re-runs).
set -u
OUT=${OUT:-/var/tmp/codex-langprov}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
OWNER=${OWNER:-none}
mkdir -p "$OUT/meta"
LOG="$OUT/langprov.log"
TAB=$(printf '\t')
SEQ=0
log() { echo "$*" | tee -a "$LOG"; }

if [ -f "$OUT/meta/langprov_finished" ] && [ "${FORCE_LANG:-0}" != 1 ]; then
  log "-- languages already provisioned in this OUT (meta/langprov_finished; FORCE_LANG=1 to re-run)"
  exit 0
fi

: >"$OUT/meta/lang_commands.tsv"
: >"$OUT/meta/lang_rc.tsv"
lang_step() {
  SEQ=$((SEQ + 1))
  echo "${SEQ}${TAB}$*" >>"$OUT/meta/lang_commands.tsv"
  echo "\$ $*" >>"$LOG"
  echo "--- step $SEQ" >>"$LOG"
  "$@" >>"$LOG" 2>&1
  _rc=$?
  echo "rc=$_rc" >>"$LOG"
  echo "${SEQ}${TAB}rc=${_rc}${TAB}$*" >>"$OUT/meta/lang_rc.tsv"
  return $_rc
}

pm() {  # pm <pkg...> — install with the family's package manager; returns its rc
  case "$OWNER" in
    dpkg)
      export DEBIAN_FRONTEND=noninteractive
      lang_step apt-get install -y --no-install-recommends "$@" ;;
    rpm)
      lang_step dnf install -y --setopt=tsflags=nodocs "$@" ;;
    pacman)
      lang_step pacman -S --needed --noconfirm "$@" ;;
    apk)
      lang_step apk add --no-cache "$@" ;;
    zypper)
      lang_step zypper -n install "$@" ;;
    portage)
      lang_step emerge -q --noreplace "$@" ;;
    nix)
      lang_step nix-env -iA "$@" ;;
    brew)
      # darwin (S1): Homebrew; never auto-update or clean up inside the capture
      HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 lang_step brew install "$@" ;;
    *)
      log "-- unknown owner '$OWNER': language packages skipped"
      return 1 ;;
  esac
}

install_batch() {  # $1 = file with one package per line
  [ -s "$1" ] || return 0
  PKGS=$(tr '\n' ' ' <"$1")
  [ -n "$PKGS" ] || return 0
  # shellcheck disable=SC2086
  pm $PKGS && return 0
  log "-- batch failed; installing one by one"
  # shellcheck disable=SC2086
  for p in $PKGS; do pm "$p" || log "-- absent (install failed): $p"; done
}

log "== lang provision start $(date -u +%FT%TZ) owner=$OWNER"
case "$OWNER" in
  dpkg)   export DEBIAN_FRONTEND=noninteractive; lang_step apt-get update ;;
  pacman) lang_step pacman -Syy ;;            # stale sync db 404s on Arch ARM mirrors
  apk)    lang_step apk update ;;
  zypper) lang_step zypper -n refresh ;;
  rpm)    lang_step dnf makecache ;;
esac
install_batch "$HARVEST_DIR/lang_required.txt"
if [ "${ONLY_REQUIRED:-0}" != 1 ]; then
  install_batch "$HARVEST_DIR/lang_optional.txt"
else
  log "-- ONLY_REQUIRED=1: optional language batch skipped"
fi

if [ -f "$HARVEST_DIR/lang_post.txt" ]; then
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    log "-- post: $line"
    lang_step sh -c "$line" || true
  done <"$HARVEST_DIR/lang_post.txt"
fi

: >"$OUT/meta/dev_langs.tsv"
if [ -f "$HARVEST_DIR/lang_tools.txt" ]; then
  while IFS="$TAB" read -r lid tool; do
    [ -n "${tool:-}" ] || continue
    p=$(command -v "$tool" </dev/null 2>/dev/null || true)
    if [ -n "$p" ]; then
      case "$tool" in
        go) v=$(go version </dev/null 2>&1 | head -1 | tr -d '\r' | cut -c1-140) ;;
        sh) v=sh ;;
        *)  v=$("$tool" --version </dev/null 2>&1 | head -1 | tr -d '\r' | cut -c1-140) ;;
      esac
      printf '%s\t%s\t%s\t%s\tpresent\n' "$lid" "$tool" "$p" "$v" >>"$OUT/meta/dev_langs.tsv"
    else
      printf '%s\t%s\t-\t-\tabsent\n' "$lid" "$tool" >>"$OUT/meta/dev_langs.tsv"
    fi
  done <"$HARVEST_DIR/lang_tools.txt"
fi
date -u +%FT%TZ >"$OUT/meta/langprov_finished"
log "== lang provision done: $(grep -c 'present$' "$OUT/meta/dev_langs.tsv") present / $(grep -c 'absent$' "$OUT/meta/dev_langs.tsv") absent"
