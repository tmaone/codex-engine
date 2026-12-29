# codex fixture config.fish — every comment must survive a write byte-identically
# (comments above, below and inline; a function; an abbr; PATH written twice; unicode)

# editor and locale
set -gx EDITOR vim
set -gx LANG en_US.UTF-8 # trailing comment on the LANG line
set -gx GREETING "héllo wörld — 日本語"

# PATH is written twice; the set statement below is the effective writer
fish_add_path ~/.local/bin
set -gx PATH /usr/local/bin /usr/bin /bin

if status is-interactive
    set -gx LESS -R
    abbr --add g git
end

function codex-refresh --description "Refresh the cache"
    set -l started (date +%s)
    echo refreshing $started
    set -gx CODEX_REFRESHED 1
end

# a foreign line from upstream tooling
alias ll='ls -l'
