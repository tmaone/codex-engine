# codex fixture config.fish
# Every line here is test data: comments, blank lines and quoting stay byte-identical.

set -gx EDITOR vim
set -gx LANG en_US.UTF-8 # trailing comment on the LANG line

# PATH is written twice; the set statement below is the effective writer.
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

# A foreign line from upstream tooling
alias ll='ls -l'
