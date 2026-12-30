# Interactive fish configuration for the recall fixture corpus.
# Comments stay in the file; every variable, function and abbreviation becomes a cell.

set -gx EDITOR vim
set -gx VISUAL nvim
set -gx PAGER less
set -gx LANG en_US.UTF-8
set -gx LC_ALL en_US.UTF-8
set -gx GREETING "hello from the recall corpus"
set -gx XDG_CONFIG_HOME ~/.config
set -gx XDG_CACHE_HOME ~/.cache
set -gx XDG_DATA_HOME ~/.local/share

# PATH is extended in two places and then set explicitly; the set wins.
fish_add_path ~/.local/bin /opt/homebrew/bin
set -gx PATH /usr/local/bin /opt/homebrew/bin /usr/bin /bin
set -gx WORKER_PROCESSES 4

# A placeholder key name (the runner plants a real value only in the temp copy).
set -gx OPENAI_API_KEY "placeholder-not-a-secret"

if status is-interactive
    set -gx LESS -R
    set -gx BAT_THEME TwoDark
    set -gx HOMEBREW_NO_AUTO_UPDATE 1
    abbr --add g git
    abbr --add gs "git status --short"
    abbr --add ll "ls -l"
    abbr --add ga "git add -p"
end

function codex-refresh --description "Refresh the local discovery cache"
    set -l started (date +%s)
    echo refreshing cache since $started
    set -gx CODEX_REFRESHED 1
end

function mkcd --description "Create a directory and enter it"
    mkdir -p $argv[1]
    cd $argv[1]
end

function gst --description "Show the short git status for the current repository"
    git status --short --branch
end

function port-listener --description "List processes listening on a TCP port"
    lsof -nP -iTCP:$argv[1] -sTCP:LISTEN
end

function backup-notes --description "Copy the notes directory into a dated backup folder"
    set -l stamp (date +%Y%m%d)
    tar -czf ~/backups/notes-$stamp.tar.gz ~/notes
end

# Local overrides live in conf.d; this line intentionally stays last.
set -gx FISH_CONFIG_VERSION 3
