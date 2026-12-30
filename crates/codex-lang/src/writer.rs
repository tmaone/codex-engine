//! The canonical ASCII writer: AST → source (§8.2 + v3.9; SR-03 canonical source is ASCII).
//!
//! Rules (ORD-110 decisions, recorded in RESULT):
//! - one statement per line, two-space indentation inside blocks; a file ends with a single
//!   newline (an empty program is the empty string);
//! - operators are written in ASCII (`|>`, `&&`, `||`, `!`, `!=`, `<=`, `>=`, `==`, `=`, `..`,
//!   `in`); glyph and keyword aliases never appear;
//! - parentheses: the author's `(expr)` nodes are kept; additional parentheses are added only
//!   where the child's precedence is lower than the position requires;
//! - calls: `name(a, b)`; arguments separated by `, `; no trailing comma;
//! - blocks: `{}` when empty, otherwise `{` newline … newline `}`;
//! - strings: a short double-quoted string when every literal part fits one line (escapes
//!   `\\ \" \{ \} \t`), otherwise a backtick fence whose length is one more than the longest
//!   backtick run in the content; `r"…"` / `r```…```` for raw strings;
//! - maps `{ key: value }`, lists `[a, b]`.

use crate::ast::*;

/// Write a program as canonical ASCII source.
pub fn write_canonical(program: &Program) -> String {
    let mut out = String::new();
    for (index, stmt) in program.stmts.iter().enumerate() {
        if index > 0 {
            // A statement rendered to end with a fenced string already ends with the closing
            // fence's newline; a blank line separates it from the next statement (a single
            // newline after a fence is a continuation inside the same statement).
            let needs_blank = out.ends_with('\n');
            out.push('\n');
            if needs_blank {
                out.push('\n');
            }
        }
        write_stmt(stmt, 0, &mut out);
    }
    if !program.stmts.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_block(block: &Block, level: usize, out: &mut String) {
    if block.stmts.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for stmt in &block.stmts {
        indent(level + 1, out);
        write_stmt_inline(stmt, level + 1, out);
        out.push('\n');
    }
    indent(level, out);
    out.push('}');
}

fn write_stmt(stmt: &Stmt, level: usize, out: &mut String) {
    write_stmt_inline(stmt, level, out);
}

fn write_stmt_inline(stmt: &Stmt, level: usize, out: &mut String) {
    match &stmt.kind {
        StmtKind::Let { name, value } => {
            out.push_str("let ");
            out.push_str(name);
            out.push_str(" = ");
            write_expr(value, 0, level, out);
        }
        StmtKind::Fn {
            export,
            path,
            params,
            body,
            doc,
        } => {
            if let Some(doc) = doc {
                out.push_str("#: ");
                out.push_str(doc);
                out.push('\n');
                indent(level, out);
            }
            if *export {
                out.push_str("export ");
            }
            out.push_str("fn ");
            out.push_str(&path.join("."));
            out.push('(');
            write_params(params, level, out);
            out.push_str(") ");
            write_block(body, level, out);
        }
        StmtKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            out.push_str("if ");
            write_expr(cond, 0, level, out);
            out.push(' ');
            write_block(then_block, level, out);
            match else_branch {
                Some(ElseBranch::If(nested)) => {
                    out.push_str(" else ");
                    write_stmt_inline(nested, level, out);
                }
                Some(ElseBranch::Block(block)) => {
                    out.push_str(" else ");
                    write_block(block, level, out);
                }
                None => {}
            }
        }
        StmtKind::For { var, iter, body } => {
            out.push_str("for ");
            out.push_str(var);
            out.push_str(" in ");
            write_expr(iter, 0, level, out);
            out.push(' ');
            write_block(body, level, out);
        }
        StmtKind::While { cond, body } => {
            out.push_str("while ");
            write_expr(cond, 0, level, out);
            out.push(' ');
            write_block(body, level, out);
        }
        StmtKind::Match { scrutinee, arms } => {
            out.push_str("match ");
            write_expr(scrutinee, 0, level, out);
            if arms.is_empty() {
                out.push_str(" {}");
                return;
            }
            out.push_str(" {\n");
            for arm in arms {
                indent(level + 1, out);
                write_pattern(&arm.pattern, level + 1, out);
                out.push_str(" => ");
                match &arm.body {
                    BlockOrExpr::Expr(expr) => write_expr(expr, 0, level + 1, out),
                    BlockOrExpr::Block(block) => write_block(block, level + 1, out),
                }
                out.push('\n');
            }
            indent(level, out);
            out.push('}');
        }
        StmtKind::Assign {
            set,
            op,
            target,
            value,
        } => {
            if *set {
                out.push_str("set ");
            }
            write_expr(target, 0, level, out);
            out.push_str(match op {
                AssignOp::Set => " = ",
                AssignOp::Append => " += ",
                AssignOp::Remove => " -= ",
            });
            write_expr(value, 0, level, out);
        }
        StmtKind::Expr { expr, redirects } => {
            let mut text = String::new();
            write_expr(expr, 0, level, &mut text);
            // A trailing redirect after a multi-line (fenced) expression goes after parentheses
            // so the fence's closing line stays the end of a line inside the group. A top-level
            // `>`/`<` comparison must be parenthesised in an expression statement: outside the
            // group the statement-level parser reads `>`/`<` as a redirect (fuzz crash 77705958).
            // Any `>`/`<` comparison in an expression statement must be inside the group: at
            // statement level the parser reads `>`/`<` as a redirect, wherever the comparison
            // sits in the outer expression chain (fuzz crashes 77705958, 69225199, 391d817c).
            let redirect_like = text.contains(" > ") || text.contains(" < ");
            // A block (or map) expression must not be wrapped in `(...)` for a redirect-like
            // token inside it: at statement position `{` opens a block, while `({` parses as a
            // map literal (fuzz crash c385f17e: a block containing `{haaa} < 0`).
            let block_like = matches!(expr.kind, ExprKind::Block(_) | ExprKind::Map(_));
            let needs_group = (redirect_like && !block_like)
                || (!redirects.is_empty() && text.contains('\n') && !block_like);
            if needs_group {
                out.push('(');
                out.push_str(&text);
                out.push(')');
            } else {
                out.push_str(&text);
            }
            write_redirects(redirects, level, out);
        }
        StmtKind::Cmd {
            verb,
            args,
            actions,
            redirects,
        } => {
            out.push_str(verb);
            for arg in args {
                out.push(' ');
                let mut text = String::new();
                write_arg(arg, level, &mut text);
                // A command argument atom is a unary/postfix expression (or a prefix range); an
                // argument whose top is a binary, lambda, block or range only exists because it
                // was parenthesised in the source (or is a prefix range whose bare `..` could
                // swallow the next argument). A postfix action (`x~a`) cannot be written bare:
                // in a command argument `~` starts an action of the command, so it keeps the
                // parentheses it came from. Parentheses are not AST nodes
                // (fuzz crashes 83f7d572, c2cb6a41, 4949340d).
                let needs_parens =
                    matches!(&arg.kind, ArgKind::Expr(expr) if cmd_arg_needs_parens(expr));
                if needs_parens {
                    out.push('(');
                    out.push_str(&text);
                    out.push(')');
                } else {
                    out.push_str(&text);
                }
            }
            for action in actions {
                out.push_str(" ~");
                out.push_str(&action.name);
                if let Some(args) = &action.args {
                    write_args(args, level, out);
                }
            }
            write_redirects(redirects, level, out);
        }
    }
}

fn write_redirects(redirects: &[Redirect], level: usize, out: &mut String) {
    for redirect in redirects {
        out.push(' ');
        out.push_str(match redirect.kind {
            RedirectKind::Stdout => ">",
            RedirectKind::StdoutAppend => ">>",
            RedirectKind::Stderr => "!>",
            RedirectKind::StderrAppend => "!>>",
            RedirectKind::Both => ":>",
            RedirectKind::BothAppend => ":>>",
            RedirectKind::Stdin => "<",
        });
        out.push(' ');
        write_expr(&redirect.target, 8, level, out);
    }
}

fn write_params(params: &[Param], level: usize, out: &mut String) {
    for (index, param) in params.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push_str(&param.name);
        if let Some(annotation) = &param.annotation {
            out.push_str(": ");
            out.push_str(annotation);
        }
        if let Some(default) = &param.default {
            out.push_str(" = ");
            write_expr(default, 0, level, out);
        }
    }
}

fn write_args(args: &[Arg], level: usize, out: &mut String) {
    out.push('(');
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        write_arg(arg, level, out);
    }
    out.push(')');
}

/// Whether a command argument expression must stay parenthesised in canonical form: a top that
/// only exists parenthesised in source (binary, lambda, block, range) or a postfix chain with a
/// `~action` step (a bare `~` in a command argument starts a command action).
fn cmd_arg_needs_parens(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Binary { .. }
        | ExprKind::Lambda { .. }
        | ExprKind::Block(_)
        | ExprKind::Range { .. } => true,
        ExprKind::Postfix { base, step } => {
            matches!(step, Postfix::Action { .. }) || cmd_arg_needs_parens(base)
        }
        ExprKind::Unary { expr, .. } => cmd_arg_needs_parens(expr),
        _ => false,
    }
}

fn write_arg(arg: &Arg, level: usize, out: &mut String) {
    match &arg.kind {
        ArgKind::Expr(expr) => {
            let mut text = String::new();
            write_expr(expr, 0, level, &mut text);
            // In argument position a leading `-` followed by a letter (or `--` followed by an
            // alphanumeric) would re-lex as a flag atom; separate each leading `-` from what
            // follows so the expression re-parses as unary minus (ORD-110 canonical rule).
            if text.starts_with('-') {
                let mut rest = text.as_str();
                while let Some(stripped) = rest.strip_prefix('-') {
                    out.push_str("- ");
                    rest = stripped;
                }
                out.push_str(rest);
            } else {
                out.push_str(&text);
            }
        }
        ArgKind::Flag(text) => out.push_str(text),
        ArgKind::Named { name, value } => {
            out.push_str(name);
            out.push_str(" = ");
            write_expr(value, 0, level, out);
        }
    }
}

fn write_pattern(pattern: &Pattern, level: usize, out: &mut String) {
    match &pattern.kind {
        PatternKind::Literal(Literal::Number(raw)) => out.push_str(raw),
        PatternKind::Literal(lit) => write_literal(lit, out),
        PatternKind::Str(text) => write_str(text, level, out),
        PatternKind::Bind(name) => out.push_str(name),
        PatternKind::WildcardIf(guard) => {
            out.push_str("_ if ");
            write_expr(guard, 0, level, out);
        }
    }
}

fn write_literal(lit: &Literal, out: &mut String) {
    match lit {
        Literal::Number(raw)
        | Literal::Size(raw)
        | Literal::Duration(raw)
        | Literal::Percent(raw) => out.push_str(raw),
        Literal::Bool(true) => out.push_str("true"),
        Literal::Bool(false) => out.push_str("false"),
        Literal::Null => out.push_str("null"),
        Literal::Regex(pattern) => {
            out.push('/');
            out.push_str(pattern);
            out.push('/');
        }
        Literal::Glob(pattern) => {
            out.push('\'');
            out.push_str(pattern);
            out.push('\'');
        }
    }
}

fn expr_precedence(expr: &Expr) -> u8 {
    match &expr.kind {
        ExprKind::Binary { op, .. } => op.precedence(),
        // A prefix range (`..x`, `..`) is parsed by `parse_unary` like an operand: a following
        // binary operator can never bind into it (the Pratt loop sees it at rhs binding power),
        // so it needs no parentheses as an operand. Only a started range (`a..b`) has additive
        // range precedence. Avoids redundant parentheses tripping the depth bound
        // (fuzz crash 9f83dfc9; cf. deb8c7c0).
        ExprKind::Range { start: None, .. } => 9,
        ExprKind::Range { .. } => 4,
        ExprKind::Unary { .. } => 8,
        ExprKind::Lambda { .. } => 0,
        ExprKind::Postfix { .. } => 9,
        _ => 10,
    }
}

fn write_expr(expr: &Expr, min_prec: u8, level: usize, out: &mut String) {
    if expr_precedence(expr) < min_prec {
        out.push('(');
        write_expr_inner(expr, level, out);
        out.push(')');
    } else {
        write_expr_inner(expr, level, out);
    }
}

fn write_expr_inner(expr: &Expr, level: usize, out: &mut String) {
    match &expr.kind {
        ExprKind::Literal(lit) => write_literal(lit, out),
        ExprKind::Str(lit) => write_str(lit, level, out),
        ExprKind::List(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_expr(item, 0, level, out);
            }
            out.push(']');
        }
        ExprKind::Map(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{ ");
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                match &entry.key {
                    MapKey::Ident(name) => out.push_str(name),
                    MapKey::Str(name) => write_plain_quoted(name, out),
                }
                out.push_str(": ");
                write_expr(&entry.value, 0, level, out);
            }
            out.push_str(" }");
        }
        ExprKind::Ident(name) => out.push_str(name),
        ExprKind::EnvRead(name) => out.push_str(name),
        ExprKind::Call { name, args } => {
            out.push_str(name);
            write_args(args, level, out);
        }
        ExprKind::Block(block) => write_block(block, level, out),
        ExprKind::Lambda { params, body } => {
            if params.len() == 1
                && params[0].default.is_none()
                && params[0].annotation.is_none()
                && !params[0].name.is_empty()
            {
                out.push_str(&params[0].name);
            } else {
                out.push('(');
                write_params(params, level, out);
                out.push(')');
            }
            out.push_str(" => ");
            write_expr(body, 0, level, out);
        }
        ExprKind::Unary { op, expr } => {
            out.push_str(match op {
                UnaryOp::Not => "!",
                UnaryOp::Neg => "-",
            });
            write_expr(expr, 8, level, out);
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let prec = op.precedence();
            // A left operand that is an open range (`a..`) is parsed in the same left-associative
            // Pratt loop and its trailing `..` cannot swallow a following operator, so it needs
            // no parentheses even below the parent operator's binding power (fuzz crash
            // 4a7a1227, ORD-110): `1.. + 3` re-parses as Add(Range(1..), 3).
            if matches!(lhs.kind, ExprKind::Range { end: None, .. }) {
                write_expr_inner(lhs, level, out);
            } else {
                write_expr(lhs, prec, level, out);
            }
            out.push(' ');
            out.push_str(op.as_str());
            out.push(' ');
            write_expr(rhs, prec + 1, level, out);
        }
        ExprKind::Range { start, end } => {
            // A prefix range operand (`..x` or `..`) is written bare: consecutive `..` tokens
            // re-associate as nested prefix ranges (fuzz crash 15aa036b, ORD-110). Any other
            // operand of binding power below 5 (a comparison, a range with a start) is
            // parenthesised so the text cannot re-associate.
            if let Some(start) = start {
                // A left-associative range chain re-associates identically without parentheses
                // (`a..b..c` is `(a..b)..c`), so a nested range with a closed right side (or a
                // prefix range) is written bare; only an open-ended started range `(a..)..b`
                // keeps its parentheses (the `....` token pair and precedence). This also keeps
                // long range chains from adding syntax nesting depth (fuzz crash deb8c7c0).
                if matches!(
                    start.kind,
                    ExprKind::Range { start: None, .. } | ExprKind::Range { end: Some(_), .. }
                ) {
                    write_expr_inner(start, level, out);
                } else {
                    write_expr(start, 5, level, out);
                }
            }
            out.push_str("..");
            if let Some(end) = end {
                if matches!(end.kind, ExprKind::Range { start: None, .. }) {
                    write_expr_inner(end, level, out);
                } else {
                    write_expr(end, 5, level, out);
                }
            }
        }
        ExprKind::Postfix { base, step } => {
            write_expr(base, 9, level, out);
            match step {
                Postfix::Member { name, args } => {
                    out.push('.');
                    write_segment(name, out);
                    if let Some(args) = args {
                        write_args(args, level, out);
                    }
                }
                Postfix::Apply(args) => {
                    out.push_str(".(");
                    for (index, arg) in args.iter().enumerate() {
                        if index > 0 {
                            out.push_str(", ");
                        }
                        write_arg(arg, level, out);
                    }
                    out.push(')');
                }
                Postfix::Facet(FacetName::Name(name)) => {
                    out.push('@');
                    out.push_str(name);
                }
                Postfix::Facet(FacetName::Str(name)) => {
                    out.push('@');
                    write_plain_quoted(name, out);
                }
                Postfix::Action { name, args } => {
                    out.push('~');
                    out.push_str(name);
                    if let Some(args) = args {
                        write_args(args, level, out);
                    }
                }
                Postfix::Index(index) => {
                    out.push('[');
                    write_expr(index, 0, level, out);
                    out.push(']');
                }
                Postfix::Overlay(binds) => {
                    out.push('[');
                    for (index, bind) in binds.iter().enumerate() {
                        if index > 0 {
                            out.push_str(", ");
                        }
                        out.push_str(&bind.name);
                        if let Some(value) = &bind.value {
                            out.push_str(" = ");
                            write_expr(value, 0, level, out);
                        }
                    }
                    out.push(']');
                }
            }
        }
    }
}

fn write_segment(name: &str, out: &mut String) {
    let plain = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    if plain {
        out.push_str(name);
    } else {
        write_plain_quoted(name, out);
    }
}

/// A plain (non-interpolating) double-quoted string with minimal escapes.
fn write_plain_quoted(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn escape_lit_short(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
}

fn escape_lit_fenced(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            other => out.push(other),
        }
    }
}

fn write_str(lit: &StrLit, level: usize, out: &mut String) {
    // A non-raw string is written short whenever every literal part can be escaped into one
    // line: `\n` and `\t` have escapes; control characters are refused by the lexer except tab
    // and newline, so a parsed non-raw string is always short in canonical form.
    let short_escapeable = lit.parts.iter().all(|part| match part {
        StrPart::Lit(text) => text
            .chars()
            .all(|c| !c.is_control() || c == '\n' || c == '\t'),
        StrPart::Expr(_) => true,
    });
    if lit.raw {
        let mut content = String::new();
        for part in &lit.parts {
            if let StrPart::Lit(text) = part {
                content.push_str(text);
            } else if let StrPart::Expr(expr) = part {
                content.push('{');
                write_expr(expr, 0, level, &mut content);
                content.push('}');
            }
        }
        // A raw string is written short when it has no newline and no `"` (raw short strings
        // keep any other character, CR included, verbatim; only a newline forces a fence and a
        // fence would add its own trailing newline, fuzz crash 9818a22f).
        if !content.contains('\n') && !content.contains('"') {
            out.push_str("r\"");
            out.push_str(&content);
            out.push('"');
        } else {
            write_fenced(&content, true, out);
        }
        return;
    }
    if short_escapeable {
        out.push('"');
        for part in &lit.parts {
            match part {
                StrPart::Lit(text) => escape_lit_short(text, out),
                StrPart::Expr(expr) => {
                    out.push('{');
                    write_expr(expr, 0, level, out);
                    out.push('}');
                }
            }
        }
        out.push('"');
        return;
    }
    let mut content = String::new();
    for part in &lit.parts {
        match part {
            StrPart::Lit(text) => escape_lit_fenced(text, &mut content),
            StrPart::Expr(expr) => {
                content.push('{');
                write_expr(expr, 0, level, &mut content);
                content.push('}');
            }
        }
    }
    write_fenced(&content, false, out);
}

/// A backtick fence long enough that no line of `content` is a closing fence; the content is
/// written at column 0 (canonical: no dedent) and always ends with a newline before the fence.
fn write_fenced(content: &str, raw: bool, out: &mut String) {
    let mut longest_backtick_run = 0usize;
    let mut run = 0usize;
    for c in content.chars() {
        if c == '`' {
            run += 1;
            longest_backtick_run = longest_backtick_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence_len = 3.max(longest_backtick_run + 1);
    let fence: String = "`".repeat(fence_len);
    if raw {
        out.push('r');
    }
    out.push_str(&fence);
    out.push('\n');
    out.push_str(content);
    if !content.is_empty() && !content.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&fence);
    // The closing fence ends its line: nothing may follow it on the same line (the parser's
    // "closing fence alone on its line" rule), and the newline is inert after a fenced string
    // (skip_after_fenced) so an enclosing expression can continue on the next line.
    out.push('\n');
}
