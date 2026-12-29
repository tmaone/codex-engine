### S.1 Grammar delta (§8.2)

```
fn_def      := [ "export" ] "fn" mount_path "(" [ params ] ")" block
mount_path  := ident { "." ident }                      # fn files.markdowns(dir = ".") { … }

lambda      := ident "=>" expr | "(" [ params ] ")" "=>" expr
primary     := … | lambda                               # f => f.ext == "md"

args        := [ arg { "," arg } ]
arg         := ENV_IDENT "=" expr                       # env binding (callable has an env card)
             | ident "=" expr                           # named switch
             | expr
ENV_IDENT   := ^[A-Z_][A-Z0-9_]*$

postfix     := primary { "." segment [ "(" args ")" ] | "." "(" args ")" | "[" brackets "]" | facet | action }
brackets    := env_overlay | expr                       # overlay if ENV_IDENT[=expr] list, else index
env_overlay := env_bind { "," env_bind }
env_bind    := ENV_IDENT [ "=" expr ]
action      := "~" ident [ "(" args ")" ]               # ~verify ~on_fail ~dry_run ~undo

cmd_stmt    := verb_ident { arg_atom } { action }       # statement start only (D-2); copy a b
literal     := … | glob_lit                             # '*.md' — a Query, not a Str
glob_lit    := "'" { glob_char } "'"
```

`"…"` stays the only string; `'…'` is a glob/selector literal (D-3). `~` actions must be known
names (`verify`, `on_fail`, `dry_run`, `undo`); anything else is a parse error, never a comment.
