dnf install -y -q man-db man-pages info bash-completion
dnf group install -y -q standard >/dev/null 2>&1 || true
