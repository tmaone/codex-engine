# Tool defaults loaded for every shell.
set -gx RIPGREP_CONFIG_PATH ~/.config/ripgrep/config.toml
set -gx FZF_DEFAULT_COMMAND "rg --files --hidden --follow"
set -gx FZF_DEFAULT_OPTS "--height 40% --border --layout=reverse"
set -gx EZA_ICON_SPACING 2
set -gx FD_DEFAULT_OPTS "--hidden --follow"

function pls --description "List files with the eza long view and icons"
    eza --long --git --icons $argv
end

function rgi --description "Search file contents with ripgrep ignoring gitignore"
    rg --no-ignore --hidden $argv
end
