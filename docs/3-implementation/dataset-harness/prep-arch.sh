# Arch Linux ARM (menci/archlinuxarm) ships no pacman databases and an old package set.
# pacman 7's sandbox (Landlock ruleset + switch to user 'alpm') cannot be applied in a default
# Docker container -> --disable-sandbox. No 'info' package in Arch (texinfo is dev-oriented, skipped).
pacman -Syu --noconfirm --needed --disable-sandbox man-db man-pages bash-completion
