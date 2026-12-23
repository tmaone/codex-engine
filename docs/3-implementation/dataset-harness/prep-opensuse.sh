zypper -n --gpg-auto-import-keys refresh
zypper -n install -y man man-pages bash-completion info
zypper -n install -y -t pattern base enhanced_base >/dev/null 2>&1 || true
