# Git and navigation abbreviations.
abbr --add gco "git checkout"
abbr --add gcm "git commit -m"
abbr --add gp "git push"
abbr --add gl "git log --oneline --graph --decorate"
abbr --add gd "git diff --stat"
abbr --add ll "ls -l"
abbr --add la "ls -la"
abbr --add .. "cd .."

function gclean --description "Delete merged git branches and prune remotes"
    git remote prune origin
    git branch --merged | rg -v "main|master" | xargs -r git branch -d
end
