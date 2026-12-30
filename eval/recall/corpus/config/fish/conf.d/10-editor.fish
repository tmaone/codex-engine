# Editor and pager environment shared by terminal tools.
set -gx EDITOR nvim
set -gx VISUAL nvim
set -gx SUDO_EDITOR nvim
set -gx LESS -R -F -X
set -gx MANPAGER "sh -c 'col -bx | bat -l man -p'"
set -gx BAT_PAGER less
set -gx BAT_STYLE plain
set -gx GIT_EDITOR nvim
