# Prompt integration and shell history settings.
set -gx STARSHIP_CONFIG ~/.config/starship.toml
set -gx PROMPT "❯ "
set -gx FISH_USER_KEY_BINDINGS codex_bindings
set -gx fish_history codex_recall_history
set -gx DIRENV_LOG_FORMAT ""
set -gx AUTONVM_ENABLED 1

function activate-venv --description "Activate a Python virtual environment by name"
    source ~/.venv/$argv[1]/bin/activate.fish
end
