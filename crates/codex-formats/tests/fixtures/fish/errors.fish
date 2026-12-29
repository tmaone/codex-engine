# A file whose later line trips the grammar (tolerant-outer: the rest stays usable)
set -gx EDITOR vim
set -gx A 1
command ls $dir | string match -r ^"bin.*"
set -gx B 2
