# quoting and flags fixture
set -gx QUOTED "a b"
set -Ux SHARED 'lit eral'
set -l LOCAL 1 2 3
set -gx APPENDED one
set --append APPENDED two
set -gx PATH $PATH /already/expanded
abbr -a ll 'ls -l' # list the directory
abbr --erase gone
