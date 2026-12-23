export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends man-db manpages info bash-completion groff
apt-get install -y -qq --no-install-recommends tasksel >/dev/null 2>&1 || true
tasksel --task-packages standard 2>/dev/null | xargs -r apt-get install -y -qq --no-install-recommends || true
